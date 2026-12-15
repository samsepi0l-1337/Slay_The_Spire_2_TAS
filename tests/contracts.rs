mod common;

use common::{combat, frame_line, game_over, loading, map, screen, victory};
use proptest::prelude::*;
use serde_json::json;
use sts2_tas::encode::{action_obs, token};
use sts2_tas::outcome::RewardTracker;
use sts2_tas::snapshot::{Action, FrameReader, Snapshot};
use sts2_tas::transport::action_line;

#[test]
fn seeded_smoke_matches_recorded_cpu_output() {
    tch::manual_seed(7);
    let args = ["tas", "smoke", "--fixture", common::FIXTURE].map(String::from);
    let actual: serde_json::Value =
        serde_json::from_str(&sts2_tas::cli::run(args.to_vec()).unwrap()).unwrap();
    let golden: serde_json::Value =
        serde_json::from_str(include_str!("../data/fixtures/smoke-seed-7.json")).unwrap();
    for field in ["phase", "schema_version", "valid_actions"] {
        assert_eq!(actual[field], golden[field]);
    }
    assert_eq!(actual["probs"].as_array().unwrap().len(), 4);
    for path in ["/value", "/probs/0", "/probs/1", "/probs/2", "/probs/3"] {
        let scalar = |report: &serde_json::Value| report.pointer(path).unwrap().as_f64().unwrap();
        assert!(
            (scalar(&actual) - scalar(&golden)).abs() < 1e-5,
            "{path}: {actual}"
        );
    }
}

#[test]
fn each_action_indexes_its_own_list() {
    let mut snapshot = combat();
    let cases = [
        ("play_card", "hand_slot", 2),
        ("use_potion", "potion_slot", 1),
        ("discard_potion", "potion_slot", 1),
        ("choose_map_node", "node_slot", 3),
        ("choose_reward", "choice_slot", 4),
        ("choose_event_option", "choice_slot", 5),
        ("choose_rest_option", "choice_slot", 6),
        ("shop_buy", "item_slot", 7),
    ];
    snapshot.map_choices.resize(3, Default::default());
    snapshot.reward_choices.resize(4, Default::default());
    snapshot.event_choices.resize(5, Default::default());
    snapshot.rest_choices.resize(6, Default::default());
    snapshot.shop_choices.resize(7, Default::default());
    for (kind, key, size) in cases {
        for index in (-1..=8).chain([i64::MIN, i64::MAX]) {
            snapshot.valid_actions = vec![Action {
                action_type: kind.into(),
                args: [(key.into(), index)].into(),
            }];
            let valid = (0..size).contains(&index);
            assert_eq!(snapshot.validate().is_ok(), valid, "{kind} at {index}");
            if size >= 3 {
                assert_eq!(
                    snapshot.choice_for(&snapshot.valid_actions[0]).is_some(),
                    valid
                );
            }
        }
    }
}

#[test]
fn duplicate_payload_fields_keep_the_last_value() {
    let mut reader = FrameReader::default();
    let frame = r#"{"sequence":1,"payload":{"schema_version":2,"schema_version":1}}"#;
    assert_eq!(reader.accept(frame).unwrap().schema_version, 1);
}

#[test]
fn corrupt_ignored_payload_values_leave_sequence_available() {
    let fixture = include_str!("../data/fixtures/telemetry-combat.json");
    let good = format!(r#"{{"sequence":1,"payload":{fixture}}}"#);
    for invalid in [
        r#""\uD800""#,
        r#""\uDC00""#,
        r#"[{"nested":"\uD800"}]"#,
        "1e999",
    ] {
        let bad = good.replace(r#""live""#, invalid);
        let mut reader = FrameReader::default();
        let rejected = reader.accept(&bad).map(|s| s.valid_actions.len());
        let retry = reader.accept(&good).map(|s| s.valid_actions.len());
        assert!(
            rejected.is_err(),
            "{invalid}: bad={rejected:?} retry={retry:?}"
        );
        assert_eq!(retry.unwrap(), 4);
    }
}

#[cfg(windows)]
#[test]
fn named_pipe_receives_a_bom_frame_and_sends_a_control() {
    use std::io::Write;
    use std::time::Duration;
    use sts2_tas::transport::{connect, control_line, frames};
    let name = format!("sts2-test-{}", std::process::id());
    let mut server = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-Command",
            r#"
            $ErrorActionPreference = 'Stop'
            $pipe = [IO.Pipes.NamedPipeServerStream]::new($env:TEST_PIPE)
            $pipe.WaitForConnectionAsync().Wait(15000) | Out-Null
            $writer = [IO.StreamWriter]::new($pipe, [Text.Encoding]::UTF8)
            $writer.WriteLine('{"sequence":1,"payload":{"schema_version":1,"phase":"map"}}')
            $writer.Flush()
            $line = [IO.StreamReader]::new($pipe).ReadLine() | ConvertFrom-Json
            if ($line.character -ne 'SILENT') {exit 1}
        "#,
        ])
        .env("TEST_PIPE", &name)
        .spawn()
        .unwrap();
    let (reader, mut writer) = connect(&format!("pipe:{name}"), Duration::from_secs(10)).unwrap();
    assert_eq!(frames(reader).next().unwrap().phase, "map");
    writeln!(writer, "{}", control_line("SILENT")).unwrap();
    drop(writer);
    assert!(server.wait().unwrap().success());
}

#[test]
fn selection_slots_preserve_kind_id_and_index_on_the_wire() {
    let choices = json!([
        {"kind":"card","id":"DEFEND_SILENT"},
        {"kind":"bundle","id":"CLOAK_AND_DAGGER+PREDATOR+SPEEDSTER"},
        {"kind":"relic","id":"BURNING_BLOOD"},
        {"kind":"cell","id":"2,4"},
        {"kind":"confirm","id":"CONFIRM"},
        {"kind":"skip","id":"SKIP"},
        {"kind":"proceed","id":"PROCEED"}
    ]);
    for phase in ["combat", "card_reward"] {
        let mut s = screen(
            phase,
            "rewards",
            "reward_choices",
            choices.clone(),
            json!([]),
        );
        for (i, choice) in s.reward_choices.iter().enumerate() {
            let a = Action {
                action_type: "choose_reward".into(),
                args: [("choice_slot".into(), i as i64)].into(),
            };
            let command: serde_json::Value = serde_json::from_str(&action_line(&a)).unwrap();
            assert_eq!(command["action"]["args"]["choice_slot"], i);
            assert_eq!(s.choice_for(&a), Some(choice));
            assert_eq!(
                action_obs(&s, &a).token,
                token(&format!("choose_reward:{}", choice.kind), &choice.id)
            );
            s.valid_actions.push(a);
        }
        s.validate().unwrap();
    }
}

proptest! {
    // 91cd385: PowerShell 5.1 writes a BOM. Rejection must not consume a sequence number.
    #[test]
    fn bom_and_bad_payloads_do_not_lose_a_retry(n in any::<i64>(), hp in 1..200i64) {
        let mut s = combat();
        s.player.hp = hp;
        let bom = "\u{feff}";
        prop_assert_eq!(Snapshot::parse(&format!("{bom}{}", serde_json::to_string(&s).unwrap())).unwrap(), s.clone());
        let mut reader = FrameReader::default();
        let mut bad = s.clone();
        bad.schema_version = 0;
        prop_assert!(reader.accept(&frame_line(n, &bad)).is_err());
        let line = format!("{bom}{}", frame_line(n, &s));
        prop_assert_eq!(reader.accept(&line).unwrap(), s);
        prop_assert!(reader.accept(&line).is_err());
    }
}

#[test]
fn every_supplied_target_is_bounded_even_without_a_primary_slot() {
    for kind in ["end_turn", "leave_room"] {
        for n in 0..=3 {
            let mut s = combat();
            s.enemies.resize(n, Default::default());
            for target in [i64::MIN, -1, 0, 1, 2, 3, i64::MAX] {
                s.valid_actions = vec![Action {
                    action_type: kind.into(),
                    args: [("target_slot".into(), target)].into(),
                }];
                assert_eq!(
                    s.validate().is_ok(),
                    (0..n as i64).contains(&target),
                    "{kind}, enemies={n}, target={target}"
                );
            }
        }
    }
}

#[test]
fn all_short_run_traces_match_the_reward_machine() {
    let mut elite = combat();
    elite.extras.insert("room".into(), json!("elite"));
    let mut boss = combat();
    boss.extras.insert("room".into(), json!("boss"));
    let alphabet = [
        loading(),
        map(1),
        combat(),
        elite,
        boss,
        game_over(),
        victory(),
    ];
    // -1 = between runs, 0 = travelling, 1..3 = pending win.
    for mut trace in 0..7usize.pow(5) {
        let mut model = -1;
        let mut tracker = RewardTracker::default();
        for _ in 0..5 {
            let event = trace % 7;
            trace /= 7;
            let (next, reward) = match event {
                0 => (model, 0),
                1 => (0, model.max(0)),
                2..=4 => (event as i32 - 1, 0),
                _ if model == -1 => (-1, 0),
                5 => (-1, -1),
                _ => (-1, 10),
            };
            let got = tracker.observe(&alphabet[event]);
            assert_eq!(
                (got.reward, got.done, got.cleared),
                (reward as f32, next == -1 && model != -1, reward == 10)
            );
            assert_eq!(tracker.run_over(), next == -1);
            model = next;
        }
    }
}
