mod common;

use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

use common::*;
use serde_json::{Value, json};
use sts2_tas::live::{LiveConfig, STALL_LIMIT, run, should_command};
use sts2_tas::ppo::PpoConfig;

fn config(dir: &std::path::Path, characters: &[&str]) -> LiveConfig {
    LiveConfig {
        model_dir: dir.to_path_buf(),
        characters: characters.iter().map(|c| (*c).to_string()).collect(),
        execute: true,
        until_clear: true,
        cooldown: Duration::ZERO,
        delay: Duration::ZERO,
        max_steps: 0,
        ppo: PpoConfig {
            rollout: 4,
            epochs: 1,
            ..PpoConfig::default()
        },
        seed: 7,
    }
}

/// Two runs: IRONCLAD wins a fight, takes a reward, dies; SILENT clears. Rotation, rewards and online updates.
fn script() -> Vec<sts2_tas::snapshot::Snapshot> {
    let reward = screen(
        "card_reward",
        "rewards",
        "reward_choices",
        json!([{"kind": "card", "id": "INFLAME"}, {"kind": "skip", "id": "SKIP"}]),
        json!([
            {"action_type": "choose_reward", "args": {"choice_slot": 0}},
            {"action_type": "choose_reward", "args": {"choice_slot": 1}}
        ]),
    );
    let rest = screen(
        "rest",
        "world",
        "rest_choices",
        json!([{"kind": "rest", "id": "HEAL"}, {"kind": "rest", "id": "SMITH"}]),
        json!([
            {"action_type": "choose_rest_option", "args": {"choice_slot": 0}},
            {"action_type": "choose_rest_option", "args": {"choice_slot": 1}},
            {"action_type": "leave_room", "args": {}}
        ]),
    );
    vec![
        game_over(),
        loading(),
        map(1),
        combat(),
        combat(),
        reward,
        loading(),
        rest,
        game_over(),
        played(map(1), "SILENT"),
        played(combat(), "SILENT"),
        played(victory(), "SILENT"),
    ]
}

fn sent(out: &[u8]) -> Vec<Value> {
    String::from_utf8_lossy(out)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn live_loop_rotates_characters_updates_and_stops_after_all_clear() {
    let dir = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    let summary = run(
        script().into_iter(),
        &mut out,
        &config(dir.path(), &["IRONCLAD", "SILENT"]),
    )
    .unwrap();
    let controls: Vec<_> = sent(&out)
        .into_iter()
        .filter_map(|line| line.get("character").cloned())
        .collect();
    assert_eq!(controls, ["IRONCLAD", "SILENT", "IRONCLAD"]);
    assert_eq!(summary.commands, 7);
    assert_eq!(summary.runs, 2);
    let logged = sts2_tas::dataset::load(&dir.path().join(sts2_tas::dataset::FILE)).unwrap();
    for pair in logged.windows(2) {
        assert_eq!(
            pair[0].run != pair[1].run,
            pair[0].done,
            "run id changes exactly after done"
        );
    }
    assert!(!summary.cleared, "IRONCLAD has not cleared yet");
    assert_eq!(summary.characters["IRONCLAD"].runs, 1);
    assert_eq!(summary.characters["SILENT"].clears, 1);
    assert!(summary.updates >= 1);
    assert!(dir.path().join("ironclad/agent.safetensors").exists());
    assert!(dir.path().join("silent/meta.json").exists());
    let log = std::fs::read_to_string(dir.path().join("runs.jsonl")).unwrap();
    assert_eq!(log.lines().count(), 2);
    let status: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("status.json")).unwrap())
            .unwrap();
    assert!(status["commands"].as_u64().unwrap() > 0);
}

#[test]
fn restarted_agent_continues_the_rotation_after_the_last_logged_run() {
    // Rounds 74-79: every round restarts the agent; starting from IRONCLAD each time, REGENT and NECROBINDER never ran.
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(dir.path(), &["IRONCLAD", "SILENT", "DEFECT"]);
    let path = dir.path().join("runs.jsonl");
    std::fs::write(&path, b"{").unwrap();
    let mut first = Vec::new();
    run(script().into_iter(), &mut first, &cfg).unwrap();
    assert_eq!(sent(&first)[0]["character"], "IRONCLAD");
    let log = std::fs::read(&path).unwrap();
    for tail in [b"".as_slice(), b"{\"character\":", b"\xf0\x9f\n \r\n{"] {
        std::fs::write(&path, [log.as_slice(), tail].concat()).unwrap();
        let mut out = Vec::new();
        let frames = vec![played(map(1), "DEFECT"), victory()];
        run(frames.into_iter(), &mut out, &cfg).unwrap();
        assert_eq!(sent(&out)[0]["character"], "DEFECT", "tail {tail:?}");
        let bytes = std::fs::read(&path).unwrap();
        let row = bytes.split_inclusive(|&b| b == b'\n').next_back().unwrap();
        let appended: Value = serde_json::from_slice(row).unwrap();
        assert_eq!(appended["character"], "DEFECT");
    }
}

#[test]
fn single_model_stops_on_clear_max_steps_and_observe_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    let summary = run(
        vec![map(1), combat(), victory(), map(2)].into_iter(),
        &mut out,
        &config(dir.path(), &[]),
    )
    .unwrap();
    assert!(summary.cleared);
    assert!(summary.current.is_none() && summary.characters.is_empty());
    assert!(dir.path().join("shared/agent.safetensors").exists());
    let mut cfg = config(dir.path(), &["DEFECT"]);
    cfg.execute = false;
    cfg.max_steps = 2;
    let mut quiet = Vec::new();
    let summary = run(
        vec![
            played(map(1), "DEFECT"),
            played(combat(), "DEFECT"),
            played(combat(), "DEFECT"),
        ]
        .into_iter(),
        &mut quiet,
        &cfg,
    )
    .unwrap();
    assert_eq!(summary.commands, 2);
    assert!(quiet.is_empty(), "observe-only sends nothing");
    assert_eq!(summary.current.as_deref(), Some("DEFECT"));
    let mut enemy_turn = combat();
    enemy_turn.valid_actions.clear();
    let summary = run(
        vec![enemy_turn, game_over()].into_iter(),
        &mut Vec::new(),
        &config(dir.path(), &[]),
    )
    .unwrap();
    assert_eq!(
        (
            summary.runs,
            summary.commands,
            summary.transitions,
            summary.cleared
        ),
        (1, 0, 0, false)
    );
}

/// DEFECT is locked: the game plays IRONCLAD, so that run is learned as IRONCLAD; DEFECT stays requested.
#[test]
fn locked_character_falls_back_to_the_played_one() {
    let dir = tempfile::tempdir().unwrap();
    let summary = run(
        vec![map(1), combat(), combat(), victory()].into_iter(),
        &mut Vec::new(),
        &config(dir.path(), &["DEFECT", "SILENT"]),
    )
    .unwrap();
    assert_eq!(summary.runs, 1);
    assert_eq!(
        summary.characters.keys().collect::<Vec<_>>(),
        ["DEFECT", "IRONCLAD", "SILENT"]
    );
    assert_eq!(summary.characters["IRONCLAD"].clears, 1);
    assert_eq!(summary.characters["DEFECT"].runs, 0);
    assert!(dir.path().join("ironclad/meta.json").exists());
    assert_eq!(
        summary.current.as_deref(),
        Some("DEFECT"),
        "rotation wraps back to DEFECT"
    );
}

/// A screen that ignores commands: after STALL_LIMIT identical decisions the loop keeps sending but stops learning.
#[test]
fn stalled_screen_is_not_learned_from() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = config(dir.path(), &["IRONCLAD"]);
    cfg.ppo.rollout = 1000;
    let frames = vec![combat(); STALL_LIMIT as usize + 10];
    let summary = run(frames.into_iter(), &mut Vec::new(), &cfg).unwrap();
    assert_eq!(summary.commands, u64::from(STALL_LIMIT) + 10);
    assert_eq!(summary.stalled, 10);
    assert_eq!(summary.transitions, u64::from(STALL_LIMIT) - 1);
    let logged = sts2_tas::dataset::load(&dir.path().join(sts2_tas::dataset::FILE)).unwrap();
    assert_eq!(
        logged.len() as u64,
        summary.transitions,
        "every learned transition is logged"
    );
}

#[test]
fn should_command_waits_on_loading_terminal_and_cooldown() {
    let c = combat();
    assert!(should_command(&c, None, Duration::from_secs(5)));
    assert!(!should_command(&loading(), None, Duration::ZERO));
    assert!(!should_command(&game_over(), None, Duration::ZERO));
    let mut terminal = combat();
    terminal.phase = "terminal".into();
    assert!(!should_command(&terminal, None, Duration::ZERO));
    let key = (c.screen_id.clone(), c.phase.clone(), c.act, c.floor);
    assert!(!should_command(
        &c,
        Some(&(key.clone(), Instant::now())),
        Duration::from_secs(5)
    ));
    assert!(should_command(
        &c,
        Some(&(key, Instant::now())),
        Duration::ZERO
    ));
    assert!(should_command(
        &map(3),
        Some(&(("x".into(), "y".into(), 0, 0), Instant::now())),
        Duration::from_secs(5)
    ));
}

/// The decision log is best effort: an unwritable log does not stop play or learning.
#[test]
fn unwritable_decision_log_does_not_stop_play() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(sts2_tas::dataset::FILE)).unwrap();
    let mut cfg = config(dir.path(), &["IRONCLAD"]);
    cfg.ppo.rollout = 1000;
    let summary = run(
        vec![combat(), combat(), combat()].into_iter(),
        &mut Vec::new(),
        &cfg,
    )
    .unwrap();
    assert_eq!((summary.commands, summary.transitions), (3, 2));
}

/// Bridge contract: while earlier plays still resolve, combat frames carry no actions (round 12: a stale-energy
/// replay was Canceled); the agent sends nothing for them and learns only across commanded frames.
#[test]
fn busy_combat_frames_wait_without_commands() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = config(dir.path(), &["IRONCLAD"]);
    cfg.ppo.rollout = 1000;
    let mut busy = combat();
    busy.valid_actions.clear();
    let frames = vec![combat(), busy.clone(), busy, combat()];
    let mut out = Vec::new();
    let summary = run(frames.into_iter(), &mut out, &cfg).unwrap();
    assert_eq!(summary.commands, 2);
    assert_eq!(summary.transitions, 1);
    assert_eq!(sent(&out).len(), 3, "control + two actionable frames");
}

/// End to end through the real binary: TCP bridge stand-in streams frames, the agent answers with commands.
#[test]
fn binary_plays_over_tcp_and_smoke_runs() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let frames: Vec<String> = [map(1), combat(), victory()]
        .into_iter()
        .enumerate()
        .map(|(i, s)| frame_line(i as i64 + 1, &played(s, "REGENT")))
        .collect();
    let server = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(conn.try_clone().unwrap());
        let mut received = Vec::new();
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        received.push(line.clone());
        for frame in &frames {
            writeln!(conn, "{frame}").unwrap();
            if !frame.contains("victory") {
                line.clear();
                reader.read_line(&mut line).unwrap();
                received.push(line.clone());
            }
        }
        received
    });
    let dir = tempfile::tempdir().unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_sts2-tas"))
        .args([
            "play",
            "--transport",
            &format!("tcp:127.0.0.1:{port}"),
            "--model-dir",
        ])
        .arg(dir.path())
        .args([
            "--characters",
            "regent",
            "--execute",
            "--until-clear",
            "--cooldown",
            "0",
            "--delay",
            "0",
            "--rollout",
            "2",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let received = server.join().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&received[0]).unwrap(),
        json!({"character": "REGENT"})
    );
    assert_eq!(
        serde_json::from_str::<Value>(&received[1]).unwrap()["action"]["action_type"],
        "choose_map_node"
    );
    let summary: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(summary["characters"]["REGENT"]["clears"], 1);
    assert_eq!(summary["cleared"], true);

    let smoke = std::process::Command::new(env!("CARGO_BIN_EXE_sts2-tas"))
        .args(["smoke", "--fixture", FIXTURE])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&smoke.stdout).unwrap();
    assert_eq!(report["valid_actions"], 4);
    let bad = std::process::Command::new(env!("CARGO_BIN_EXE_sts2-tas"))
        .args(["play", "--characters", "watcher"])
        .output()
        .unwrap();
    assert!(!bad.status.success());
}

#[test]
fn cli_play_without_characters_uses_shared_model() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        writeln!(conn, "{}", frame_line(1, &victory())).unwrap();
    });
    let dir = tempfile::tempdir().unwrap();
    let args = [
        "sts2-tas",
        "play",
        "--transport",
        &format!("tcp:127.0.0.1:{port}"),
        "--model-dir",
        dir.path().to_str().unwrap(),
        "--delay",
        "0",
    ];
    let summary: Value =
        serde_json::from_str(&sts2_tas::cli::run(args.map(String::from).to_vec()).unwrap())
            .unwrap();
    server.join().unwrap();
    assert_eq!(summary["current"], Value::Null);
    assert_eq!(summary["commands"], 0);
}
