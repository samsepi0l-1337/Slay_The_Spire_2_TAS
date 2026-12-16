#![allow(dead_code)]

use serde_json::{Value, json};
use sts2_tas::snapshot::Snapshot;

pub const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/data/fixtures/telemetry-combat.json"
);

pub fn combat_json() -> Value {
    serde_json::from_str(include_str!("../../data/fixtures/telemetry-combat.json")).unwrap()
}

pub fn combat() -> Snapshot {
    serde_json::from_value(combat_json()).unwrap()
}

pub fn with(mut base: Value, patch: Value) -> Snapshot {
    for (key, value) in patch.as_object().unwrap() {
        base[key] = value.clone();
    }
    serde_json::from_value(base).unwrap()
}

/// Out-of-combat frame for a decision screen.
pub fn screen(
    phase: &str,
    ui: &str,
    choices_key: &str,
    choices: Value,
    actions: Value,
) -> Snapshot {
    let mut base = combat_json();
    base["phase"] = json!(phase);
    base["screen_id"] = json!(phase);
    base["enemies"] = json!([]);
    base["hand"] = json!([]);
    base["extras"] = json!({"ui": ui, "character": "IRONCLAD"});
    base[choices_key] = choices;
    base["valid_actions"] = actions;
    serde_json::from_value(base).unwrap()
}

pub fn map(floor: i64) -> Snapshot {
    let mut s = screen(
        "map",
        "map",
        "map_choices",
        json!([{"kind": "monster", "id": "MONSTER"}, {"kind": "elite", "id": "ELITE"}]),
        json!([
            {"action_type": "choose_map_node", "args": {"node_slot": 0}},
            {"action_type": "choose_map_node", "args": {"node_slot": 1}}
        ]),
    );
    s.floor = floor;
    s
}

pub fn game_over() -> Snapshot {
    screen("event", "game_over", "event_choices", json!([]), json!([]))
}

pub fn victory() -> Snapshot {
    let mut s = screen("event", "rewards", "event_choices", json!([]), json!([]));
    s.extras.insert("victory".into(), json!(true));
    s.act = 3;
    s.floor = 48;
    s
}

pub fn loading() -> Snapshot {
    let mut s = screen("menu", "loading", "event_choices", json!([]), json!([]));
    s.screen_id = "loading".into();
    s.extras.insert("loading".into(), json!(true));
    s
}

pub fn frame_line(sequence: i64, snapshot: &Snapshot) -> String {
    json!({"sequence": sequence, "payload": snapshot}).to_string()
}

/// The same frame as played by `character` (extras and player).
pub fn played(mut s: Snapshot, character: &str) -> Snapshot {
    s.extras.insert("character".into(), json!(character));
    s.player.character = Some(character.into());
    s
}
