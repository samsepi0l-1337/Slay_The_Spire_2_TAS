//! Live loop: read bridge frames, act with the current character's policy, score outcomes,
//! and update weights online while the game is being played.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;
use rand::SeedableRng;
use rand::rngs::StdRng;
use serde::Serialize;
use serde_json::json;
use tch::Device;

use crate::curriculum::{Curriculum, Stats};
use crate::dataset::{self, Record};
use crate::encode::{ActionObs, StateObs, action_obs, state_obs};
use crate::outcome::RewardTracker;
use crate::ppo::{Decision, Learner, PpoConfig, Transition};
use crate::snapshot::Snapshot;
use crate::transport::{action_line, control_line};

#[derive(Debug, Clone)]
pub struct LiveConfig {
    pub model_dir: PathBuf,
    pub characters: Vec<String>,
    pub execute: bool,
    pub until_clear: bool,
    pub cooldown: Duration,
    pub delay: Duration,
    pub max_steps: u64,
    pub ppo: PpoConfig,
    pub seed: u64,
}

#[derive(Debug, Default, Serialize)]
pub struct Summary {
    pub commands: u64,
    /// Decisions not learned from because the game stopped reacting (see `STALL_LIMIT`).
    pub stalled: u64,
    pub transitions: u64,
    pub updates: u64,
    pub runs: u64,
    pub cleared: bool,
    pub current: Option<String>,
    pub characters: BTreeMap<String, Stats>,
}

struct Pending {
    snapshot: Snapshot,
    state: StateObs,
    options: Vec<ActionObs>,
    decision: Decision,
    reward: f32,
}

type Key = (String, String, i64, i64);

/// Identical consecutive decision frames after which the game is treated as stuck (live: a toggle-select screen
/// repeated the same press for 10 minutes); commands continue but those transitions are not learned.
pub const STALL_LIMIT: u32 = 50;

fn decision_key(s: &Snapshot) -> Key {
    (s.screen_id.clone(), s.phase.clone(), s.act, s.floor)
}

/// Only decision frames with legal options; repeated identical screens wait `cooldown` for the game to react.
pub fn should_command(s: &Snapshot, last: Option<&(Key, Instant)>, cooldown: Duration) -> bool {
    if s.is_loading()
        || s.valid_actions.is_empty()
        || matches!(s.phase.as_str(), "menu" | "terminal")
    {
        return false;
    }
    !last.is_some_and(|(key, at)| *key == decision_key(s) && at.elapsed() < cooldown)
}

pub fn run(
    frames: impl Iterator<Item = Snapshot>,
    out: &mut dyn Write,
    cfg: &LiveConfig,
) -> Result<Summary> {
    let mut curriculum =
        (!cfg.characters.is_empty()).then(|| Curriculum::new(cfg.characters.clone()));
    if let (Some(c), Some(last)) = (curriculum.as_mut(), last_run_character(&cfg.model_dir)) {
        c.resume_after(&last);
    }
    let mut learner = load(&model_dir(&cfg.model_dir, curriculum.as_ref()), cfg)?;
    announce(out, curriculum.as_ref(), cfg.execute)?;
    let mut rng = StdRng::seed_from_u64(cfg.seed);
    let mut tracker = RewardTracker::default();
    let mut pending: Option<Pending> = None;
    let mut last: Option<(Key, Instant)> = None;
    let mut summary = Summary::default();
    let mut previous: Option<Snapshot> = None;
    let mut repeats = 0u32;
    let session = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis();
    for snapshot in frames {
        let outcome = tracker.observe(&snapshot);
        if let Some(p) = pending.as_mut() {
            p.reward += outcome.reward;
        }
        if outcome.done {
            if let Some(p) = pending.take() {
                summary.transitions += 1;
                let run = format!("{session}:{}", summary.runs);
                learn(
                    &mut learner,
                    &cfg.model_dir,
                    &run,
                    p,
                    true,
                    state_obs(&snapshot),
                )?;
            }
            learner.update()?;
            summary.runs += 1;
            log_run(
                &cfg.model_dir,
                &snapshot,
                outcome.cleared,
                curriculum.as_ref(),
            )?;
            summary.cleared |= outcome.cleared && curriculum.is_none();
            if let Some(c) = curriculum.as_mut() {
                c.finish(snapshot.floor, snapshot.act, outcome.cleared);
                summary.cleared = c.all_cleared();
            }
            if cfg.until_clear && summary.cleared {
                break;
            }
            if let Some(c) = curriculum.as_ref() {
                learner = load(&model_dir(&cfg.model_dir, Some(c)), cfg)?;
                announce(out, Some(c), cfg.execute)?;
            }
            continue;
        }
        if let (Some(c), Some(actual), false) = (
            curriculum.as_mut(),
            snapshot.character(),
            tracker.run_over(),
        ) && c.retarget(actual)
        {
            eprintln!("requested character unavailable; learning as {actual}");
            learner.update()?;
            pending = None;
            learner = load(&c.model_dir(&cfg.model_dir), cfg)?;
        }
        if !should_command(&snapshot, last.as_ref(), cfg.cooldown) {
            write_status(&cfg.model_dir, &snapshot, &summary, &learner, None)?;
            continue;
        }
        let state = state_obs(&snapshot);
        let options: Vec<ActionObs> = snapshot
            .valid_actions
            .iter()
            .map(|a| action_obs(&snapshot, a))
            .collect();
        repeats = if previous.as_ref() == Some(&snapshot) {
            repeats + 1
        } else {
            0
        };
        let stalled = repeats >= STALL_LIMIT;
        if repeats == STALL_LIMIT {
            eprintln!(
                "stalled on {} after {STALL_LIMIT} identical decisions; not learning from it",
                snapshot.screen_id
            );
        }
        if let Some(p) = pending.take()
            && !stalled
        {
            summary.transitions += 1;
            let run = format!("{session}:{}", summary.runs);
            learn(&mut learner, &cfg.model_dir, &run, p, false, state.clone())?;
        }
        summary.stalled += u64::from(stalled);
        let decision = learner.act(&state, &options, &mut rng);
        let action = &snapshot.valid_actions[decision.index];
        if cfg.execute {
            writeln!(out, "{}", action_line(action))?;
            out.flush()?;
        }
        summary.commands += 1;
        write_status(&cfg.model_dir, &snapshot, &summary, &learner, Some(action))?;
        pending = (!stalled).then(|| Pending {
            snapshot: snapshot.clone(),
            state,
            options,
            decision,
            reward: 0.0,
        });
        last = Some((decision_key(&snapshot), Instant::now()));
        previous = Some(snapshot);
        if cfg.max_steps > 0 && summary.commands >= cfg.max_steps {
            break;
        }
        std::thread::sleep(cfg.delay);
    }
    learner.save()?;
    summary.updates = learner.updates;
    summary.current = curriculum.as_ref().map(|c| c.current().to_string());
    summary.characters = curriculum.map(|c| c.stats).unwrap_or_default();
    Ok(summary)
}

/// Logs the decision for offline evaluation (`dataset`), then learns from it.
fn learn(
    learner: &mut Learner,
    dir: &Path,
    run: &str,
    p: Pending,
    done: bool,
    next_state: StateObs,
) -> Result<()> {
    let record = Record {
        run: run.to_string(),
        snapshot: p.snapshot,
        chosen: p.decision.index,
        reward: p.reward,
        done,
    };
    // The log is for offline evaluation only; failing to write it must not stop play.
    if let Err(error) = dataset::append(dir, &record) {
        eprintln!("decision log not written: {error}");
    }
    learner.record(Transition {
        state: p.state,
        options: p.options,
        chosen: p.decision.index,
        logp: p.decision.logp,
        value: p.decision.value,
        reward: p.reward,
        done,
        next_state,
    })?;
    Ok(())
}

fn model_dir(base: &Path, curriculum: Option<&Curriculum>) -> PathBuf {
    curriculum.map_or_else(|| base.join("shared"), |c| c.model_dir(base))
}

fn load(dir: &Path, cfg: &LiveConfig) -> Result<Learner> {
    Ok(Learner::load_or_new(dir, cfg.ppo, Device::cuda_if_available())?.0)
}

fn announce(out: &mut dyn Write, curriculum: Option<&Curriculum>, execute: bool) -> Result<()> {
    if let (Some(c), true) = (curriculum, execute) {
        writeln!(out, "{}", control_line(c.current()))?;
        out.flush()?;
    }
    Ok(())
}

/// Character of the newest line in runs.jsonl (written by `log_run`), if any.
fn last_run_character(base: &Path) -> Option<String> {
    let text = std::fs::read_to_string(base.join("runs.jsonl")).ok()?;
    let line = text.lines().rev().find(|l| !l.trim().is_empty())?;
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    value["character"].as_str().map(str::to_string)
}

fn log_run(
    base: &Path,
    s: &Snapshot,
    cleared: bool,
    curriculum: Option<&Curriculum>,
) -> Result<()> {
    std::fs::create_dir_all(base)?;
    let line = json!({
        "character": curriculum.map(|c| c.current().to_string()).or(s.character().map(str::to_string)),
        "floor": s.floor,
        "act": s.act,
        "cleared": cleared,
        "ts": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs(),
    });
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(base.join("runs.jsonl"))?;
    writeln!(file, "{line}")?;
    Ok(())
}

fn write_status(
    base: &Path,
    s: &Snapshot,
    summary: &Summary,
    learner: &Learner,
    action: Option<&crate::snapshot::Action>,
) -> Result<()> {
    std::fs::create_dir_all(base)?;
    let status = json!({
        "commands": summary.commands,
        "stalled": summary.stalled,
        "transitions": learner.transitions,
        "updates": learner.updates,
        "pending": learner.pending(),
        "runs": summary.runs,
        "character": s.character(),
        "phase": s.phase,
        "ui": s.extra_str("ui"),
        "act": s.act,
        "floor": s.floor,
        "hp": s.player.hp,
        "options": s.valid_actions.len(),
        "action": action,
    });
    std::fs::write(base.join("status.json"), status.to_string())?;
    Ok(())
}
