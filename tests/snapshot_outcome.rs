mod common;

use common::*;
use serde_json::json;
use sts2_tas::outcome::{
    CLEAR_REWARD, DEATH_REWARD, RewardTracker, combat_win_reward, died, run_started,
};
use sts2_tas::snapshot::{Action, FrameReader, Snapshot, slot_key};

#[test]
fn parses_fixture_with_bom_and_reads_extras() {
    let text = format!("\u{feff}{}", std::fs::read_to_string(FIXTURE).unwrap());
    let s = Snapshot::parse(&text).unwrap();
    assert_eq!(s.valid_actions.len(), 4);
    assert_eq!(s.character(), Some("IRONCLAD"));
    assert_eq!(s.extra_str("room"), Some("monster"));
    assert!(!s.is_loading());
    let mut from_player = s.clone();
    from_player.extras.remove("character");
    assert_eq!(from_player.character(), Some("IRONCLAD"));
}

#[test]
fn rejects_bad_schema_menu_actions_and_bad_slots() {
    let bad = |patch: serde_json::Value| {
        let s = with(combat_json(), patch);
        s.validate().unwrap_err().to_string()
    };
    assert!(bad(json!({"schema_version": 2})).contains("schema_version"));
    assert!(bad(json!({"phase": "menu"})).contains("menu"));
    assert!(
        bad(json!({"valid_actions": [{"action_type": "fly", "args": {}}]})).contains("unknown")
    );
    assert!(
        bad(json!({"valid_actions": [{"action_type": "play_card", "args": {}}]}))
            .contains("missing")
    );
    assert!(
        bad(json!({"valid_actions": [{"action_type": "play_card", "args": {"hand_slot": 9}}]}))
            .contains("out of range")
    );
    assert!(
        bad(json!({"valid_actions": [{"action_type": "play_card", "args": {"hand_slot": -1}}]}))
            .contains("out of range")
    );
    assert!(bad(json!({"valid_actions": [{"action_type": "play_card", "args": {"hand_slot": 0, "target_slot": 4}}]})).contains("target_slot"));
    assert!(bad(json!({"valid_actions": [{"action_type": "play_card", "args": {"hand_slot": 0, "target_slot": -1}}]})).contains("target_slot"));
    assert!(Snapshot::parse("{").is_err());
}

#[test]
fn slot_keys_and_choice_lookup_cover_every_action_type() {
    for (kind, key) in [
        ("play_card", Some("hand_slot")),
        ("choose_map_node", Some("node_slot")),
        ("choose_reward", Some("choice_slot")),
        ("choose_event_option", Some("choice_slot")),
        ("choose_rest_option", Some("choice_slot")),
        ("shop_buy", Some("item_slot")),
        ("use_potion", Some("potion_slot")),
        ("discard_potion", Some("potion_slot")),
        ("end_turn", None),
        ("leave_room", None),
        ("dance", Some("")),
    ] {
        assert_eq!(slot_key(kind), key, "{kind}");
    }
    let lists = json!([{"kind": "x", "id": "A"}]);
    let mut base = combat_json();
    for key in [
        "map_choices",
        "reward_choices",
        "event_choices",
        "rest_choices",
        "shop_choices",
    ] {
        base[key] = lists.clone();
    }
    base["valid_actions"] = json!([
        {"action_type": "choose_map_node", "args": {"node_slot": 0}},
        {"action_type": "choose_reward", "args": {"choice_slot": 0}},
        {"action_type": "choose_event_option", "args": {"choice_slot": 0}},
        {"action_type": "choose_rest_option", "args": {"choice_slot": 0}},
        {"action_type": "shop_buy", "args": {"item_slot": 0}},
        {"action_type": "discard_potion", "args": {"potion_slot": 0}},
        {"action_type": "leave_room", "args": {}}
    ]);
    let s: Snapshot = serde_json::from_value(base).unwrap();
    s.validate().unwrap();
    for action in &s.valid_actions[..5] {
        assert_eq!(s.choice_for(action).unwrap().id, "A");
    }
    assert!(s.choice_for(&s.valid_actions[5]).is_none());
    assert!(
        s.choice_for(&Action {
            action_type: "choose_reward".into(),
            args: Default::default()
        })
        .is_none()
    );
}

#[test]
fn extra_flag_accepts_bool_number_and_text() {
    let mut s = combat();
    for (value, expected) in [
        (json!(true), true),
        (json!(1), true),
        (json!("true"), true),
        (json!("1"), true),
        (json!(0), false),
        (json!(null), false),
    ] {
        s.extras.insert("victory".into(), value);
        assert_eq!(s.extra_flag("victory"), expected);
    }
    assert!(loading().is_loading());
}

#[test]
fn frame_reader_rejects_duplicates_out_of_order_and_corrupt() {
    let mut reader = FrameReader::default();
    let s = combat();
    assert!(reader.accept(&frame_line(2, &s)).is_ok());
    assert!(reader.accept(&frame_line(2, &s)).is_err());
    assert!(reader.accept(&frame_line(1, &s)).is_err());
    assert!(reader.accept("not json").is_err());
    let mut broken = serde_json::to_value(&s).unwrap();
    broken["schema_version"] = json!(9);
    assert!(
        reader
            .accept(&json!({"sequence": 3, "payload": broken}).to_string())
            .is_err()
    );
    assert!(
        reader
            .accept(&format!("\u{feff}{}", frame_line(4, &s)))
            .is_ok()
    );
}

#[test]
fn tracker_scores_wins_by_room_deaths_once_and_clears() {
    let mut t = RewardTracker::default();
    assert!(t.run_over());
    assert_eq!(
        t.observe(&game_over()).reward,
        0.0,
        "leftover game over before a run is ignored"
    );
    assert_eq!(t.observe(&map(1)).reward, 0.0);
    assert!(!t.run_over());
    let mut elite = combat();
    elite.extras.insert("room".into(), json!("elite"));
    assert_eq!(t.observe(&elite).reward, 0.0);
    assert_eq!(
        t.observe(&loading()).reward,
        0.0,
        "loading between combat and rewards keeps the win pending"
    );
    assert_eq!(t.observe(&map(2)).reward, 2.0);
    assert_eq!(t.observe(&map(2)).reward, 0.0);
    let mut dead = combat();
    dead.phase = "terminal".into();
    dead.player.hp = 0;
    assert!(died(&dead));
    let outcome = t.observe(&dead);
    assert_eq!(
        (outcome.reward, outcome.done, outcome.cleared),
        (DEATH_REWARD, true, false)
    );
    assert_eq!(
        t.observe(&game_over()).reward,
        0.0,
        "death is not double counted"
    );
    assert_eq!(t.observe(&combat()).reward, 0.0, "new run starts on combat");
    let clear = t.observe(&victory());
    assert_eq!(
        (clear.reward, clear.done, clear.cleared),
        (CLEAR_REWARD, true, true)
    );
    assert_eq!(t.observe(&victory()).reward, 0.0);
}

#[test]
fn room_weights_and_run_start() {
    let mut s = combat();
    assert_eq!(combat_win_reward(&s), 1.0);
    s.extras.insert("room".into(), json!("boss"));
    assert_eq!(combat_win_reward(&s), 3.0);
    assert!(run_started(&s));
    assert!(run_started(&map(1)));
    assert!(!run_started(&game_over()));
}
