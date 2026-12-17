mod common;

use common::*;
use rand::SeedableRng;
use rand::rngs::StdRng;
use std::time::Duration;
use sts2_tas::curriculum::{CHARACTERS, Curriculum, parse_characters};
use sts2_tas::encode::{action_obs, state_obs};
use sts2_tas::ppo::{Learner, PpoConfig, Transition, gae, sample};
use sts2_tas::transport::{action_line, connect, control_line, frames};
use tch::Device;

/// The torch RNG is global: agents built by parallel tests would shift the seeded test's initial weights.
static TORCH: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn gae_discounts_and_stops_at_done() {
    let (adv, ret) = gae(
        &[1.0, 0.0],
        &[0.0, 0.0],
        &[0.0, 2.0],
        &[false, true],
        0.5,
        1.0,
    );
    assert_eq!(adv, vec![1.0, 0.0]);
    assert_eq!(ret, vec![1.0, 0.0]);
    let (adv, _) = gae(
        &[0.0, 1.0],
        &[0.0, 0.0],
        &[0.0, 0.0],
        &[false, false],
        0.5,
        1.0,
    );
    assert_eq!(adv, vec![0.5, 1.0]);
}

#[test]
fn sample_respects_probabilities() {
    let mut rng = StdRng::seed_from_u64(0);
    assert_eq!(sample(&[0.0, 1.0, 0.0], &mut rng), 1);
    assert_eq!(
        sample(&[f32::NAN, f32::NAN], &mut rng),
        1,
        "NaN mass falls back to last"
    );
}

/// On-policy transitions: `logp` comes from the current policy, as in the live loop.
fn transitions(n: usize, reward_first: f32, probs: &[f32]) -> Vec<Transition> {
    let s = combat();
    let state = state_obs(&s);
    let options: Vec<_> = s.valid_actions.iter().map(|a| action_obs(&s, a)).collect();
    (0..n)
        .map(|i| Transition {
            state: state.clone(),
            options: options.clone(),
            chosen: i % 2,
            logp: probs[i % 2].ln(),
            value: 0.0,
            reward: if i % 2 == 0 {
                reward_first
            } else {
                -reward_first
            },
            done: i + 1 == n,
            next_state: state.clone(),
        })
        .collect()
}

#[test]
fn learner_updates_online_and_shifts_policy_towards_rewarded_option() {
    let _torch = TORCH.lock().unwrap();
    tch::manual_seed(3);
    let dir = tempfile::tempdir().unwrap();
    let cfg = PpoConfig {
        rollout: 8,
        epochs: 3,
        lr: 1e-3,
        ..PpoConfig::default()
    };
    let (mut learner, loaded) = Learner::load_or_new(dir.path(), cfg, Device::Cpu).unwrap();
    assert!(!loaded);
    assert_eq!(
        learner.update().unwrap().transitions,
        0,
        "empty buffer is a no-op"
    );
    let s = combat();
    let state = state_obs(&s);
    let options: Vec<_> = s.valid_actions.iter().map(|a| action_obs(&s, a)).collect();
    let before = learner.agent.evaluate(&state, &options).0;
    let mut updates = Vec::new();
    for _ in 0..12 {
        let probs = learner.agent.evaluate(&state, &options).0;
        for t in transitions(8, 1.0, &probs) {
            if let Some(stats) = learner.record(t).unwrap() {
                updates.push(stats);
            }
        }
    }
    assert_eq!(updates.len(), 12);
    assert!(
        updates
            .iter()
            .all(|u| u.transitions == 8 && u.jepa_loss.is_finite() && u.entropy > 0.0)
    );
    let after = learner.agent.evaluate(&state, &options).0;
    assert!(
        after[0] - after[1] > before[0] - before[1],
        "rewarded option gains probability: {before:?} -> {after:?}"
    );
    let mut rng = StdRng::seed_from_u64(1);
    let decision = learner.act(&state, &options, &mut rng);
    assert!(decision.index < options.len() && decision.logp <= 0.0);
    assert_eq!(learner.pending(), 0);
    let (reloaded, loaded) = Learner::load_or_new(dir.path(), cfg, Device::Cpu).unwrap();
    assert!(loaded);
    assert_eq!((reloaded.updates, reloaded.transitions), (12, 96));
    assert_eq!(reloaded.agent.evaluate(&state, &options).0, after);
}

#[test]
fn curriculum_parses_rotates_and_tracks_clears() {
    assert_eq!(parse_characters("all").unwrap().len(), CHARACTERS.len());
    assert_eq!(
        parse_characters(" silent , Defect ").unwrap(),
        vec!["SILENT", "DEFECT"]
    );
    assert!(parse_characters("watcher").is_err());
    assert!(parse_characters(" , ").is_err());
    let mut c = Curriculum::new(vec!["IRONCLAD".into(), "SILENT".into()]);
    assert_eq!(
        c.model_dir(std::path::Path::new("m")),
        std::path::Path::new("m/ironclad")
    );
    c.finish(9, 2, false);
    assert_eq!(c.current(), "SILENT");
    assert!(!c.all_cleared());
    c.finish(50, 3, true);
    c.finish(3, 1, true);
    assert_eq!(c.current(), "SILENT");
    assert!(c.all_cleared());
    let mut locked = Curriculum::new(vec!["DEFECT".into(), "SILENT".into()]);
    assert!(!locked.retarget("DEFECT"));
    assert!(locked.retarget("IRONCLAD"));
    assert_eq!(locked.characters, ["DEFECT", "SILENT", "IRONCLAD"]);
    assert_eq!(locked.current(), "IRONCLAD");
    assert!(
        locked.retarget("SILENT"),
        "a requested character already in the rotation"
    );
    assert_eq!((locked.characters.len(), locked.current()), (3, "SILENT"));
    let mut resumed = Curriculum::new(vec!["IRONCLAD".into(), "SILENT".into(), "DEFECT".into()]);
    resumed.resume_after("SILENT");
    assert_eq!(resumed.current(), "DEFECT");
    resumed.resume_after("DEFECT");
    assert_eq!(
        resumed.current(),
        "IRONCLAD",
        "wraps after the last character"
    );
    resumed.resume_after("WATCHER");
    assert_eq!(
        resumed.current(),
        "IRONCLAD",
        "unknown character keeps the rotation"
    );
    let iron = c.stats["IRONCLAD"];
    assert_eq!(
        (iron.runs, iron.clears, iron.best_floor, iron.best_act),
        (2, 1, 9, 2)
    );
}

#[test]
fn transport_lines_tcp_round_trip_and_errors() {
    assert_eq!(control_line("SILENT"), r#"{"character":"SILENT"}"#);
    let action: sts2_tas::snapshot::Action =
        serde_json::from_str(r#"{"action_type":"end_turn","args":{}}"#).unwrap();
    assert!(action_line(&action).contains(r#""action_type":"end_turn""#));
    assert!(connect("udp:x", Duration::from_secs(1)).is_err());
    assert!(connect("pipe:sts2-tas-test-missing", Duration::from_millis(10)).is_err());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let s = combat();
    let lines = format!(
        "{}\n\nnot-json\n{}\n{}\n",
        frame_line(1, &s),
        frame_line(1, &s),
        frame_line(2, &s)
    );
    let server = std::thread::spawn(move || {
        use std::io::Write;
        let (mut conn, _) = listener.accept().unwrap();
        conn.write_all(lines.as_bytes()).unwrap();
    });
    let (reader, _writer) =
        connect(&format!("tcp:127.0.0.1:{port}"), Duration::from_secs(2)).unwrap();
    server.join().unwrap();
    assert_eq!(
        frames(reader).count(),
        2,
        "blank, corrupt and duplicate frames are skipped"
    );
}

#[test]
fn save_reports_meta_write_failure() {
    let _torch = TORCH.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (learner, _) = Learner::load_or_new(dir.path(), PpoConfig::default(), Device::Cpu).unwrap();
    std::fs::create_dir_all(dir.path().join("meta.json")).unwrap();
    assert!(learner.save().is_err());
}
