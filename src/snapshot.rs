//! Telemetry contract emitted by `bridge/Sts2TasMod` (schema_version 1).
//! Cards, relics, potions and choices are ids only; the learner never sees hand-written card values.

use std::collections::BTreeMap;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const SCHEMA_VERSION: i64 = 1;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entity {
    pub id: String,
    pub upgraded: bool,
    pub target: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Power {
    pub id: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Enemy {
    pub id: String,
    pub hp: i64,
    pub max_hp: i64,
    pub block: i64,
    pub intent: String,
    pub intent_damage: i64,
    pub powers: Vec<Power>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Resources {
    pub stars: i64,
    pub orb_slots: i64,
    pub orbs: Vec<String>,
    pub osty_hp: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    pub hp: i64,
    pub max_hp: i64,
    pub energy: i64,
    pub max_energy: i64,
    pub block: i64,
    pub gold: i64,
    pub character: Option<String>,
    pub powers: Vec<Power>,
    pub resources: Resources,
}

/// One option of the current decision (map node, reward, shop entry, rest option, event button).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub kind: String,
    pub id: String,
    pub cost: i64,
    pub enabled: bool,
    pub stocked: bool,
    pub affordable: bool,
    pub upgraded: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            kind: String::new(),
            id: String::new(),
            cost: 0,
            enabled: true,
            stocked: true,
            affordable: true,
            upgraded: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub action_type: String,
    #[serde(default)]
    pub args: BTreeMap<String, i64>,
}

impl Action {
    pub fn arg(&self, key: &str) -> Option<i64> {
        self.args.get(key).copied()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub schema_version: i64,
    pub game_version: String,
    pub phase: String,
    pub screen_id: String,
    pub floor: i64,
    pub act: i64,
    pub player: Player,
    pub deck: Vec<Entity>,
    pub hand: Vec<Entity>,
    pub draw_pile: Vec<Entity>,
    pub discard_pile: Vec<Entity>,
    pub exhaust_pile: Vec<Entity>,
    pub enemies: Vec<Enemy>,
    pub relics: Vec<Entity>,
    pub potions: Vec<Entity>,
    pub map_choices: Vec<Choice>,
    pub reward_choices: Vec<Choice>,
    pub shop_choices: Vec<Choice>,
    pub event_choices: Vec<Choice>,
    pub rest_choices: Vec<Choice>,
    pub valid_actions: Vec<Action>,
    pub extras: Map<String, Value>,
}

/// Slot argument and the list it indexes, per action type.
pub fn slot_key(action_type: &str) -> Option<&'static str> {
    match action_type {
        "play_card" => Some("hand_slot"),
        "choose_map_node" => Some("node_slot"),
        "choose_reward" | "choose_event_option" | "choose_rest_option" => Some("choice_slot"),
        "shop_buy" => Some("item_slot"),
        "use_potion" | "discard_potion" => Some("potion_slot"),
        "end_turn" | "leave_room" => None,
        _ => Some(""),
    }
}

impl Snapshot {
    pub fn parse(text: &str) -> Result<Self> {
        let snapshot: Snapshot = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema_version != SCHEMA_VERSION {
            bail!("unsupported schema_version {}", self.schema_version);
        }
        if self.phase == "menu" && !self.valid_actions.is_empty() {
            bail!("menu snapshot advertises actions");
        }
        for action in &self.valid_actions {
            self.validate_action(action)?;
        }
        Ok(())
    }

    fn validate_action(&self, action: &Action) -> Result<()> {
        if let Some(key) = slot_key(&action.action_type) {
            if key.is_empty() {
                bail!("unknown action_type {}", action.action_type);
            }
            let Some(slot) = action.arg(key) else {
                bail!("{} missing {key}", action.action_type)
            };
            let limit = self.slot_limit(&action.action_type);
            if usize::try_from(slot).ok().is_none_or(|i| i >= limit) {
                bail!("{} {key}={slot} out of range {limit}", action.action_type);
            }
        }
        if let Some(target) = action.arg("target_slot")
            && usize::try_from(target)
                .ok()
                .is_none_or(|i| i >= self.enemies.len())
        {
            bail!("{} target_slot={target} out of range", action.action_type);
        }
        Ok(())
    }

    fn slot_limit(&self, action_type: &str) -> usize {
        match action_type {
            "play_card" => self.hand.len(),
            "use_potion" | "discard_potion" => self.potions.len(),
            _ => self.choices(action_type).len(),
        }
    }

    fn choices(&self, kind: &str) -> &[Choice] {
        match kind {
            "choose_map_node" => &self.map_choices,
            "choose_reward" => &self.reward_choices,
            "choose_event_option" => &self.event_choices,
            "choose_rest_option" => &self.rest_choices,
            "shop_buy" => &self.shop_choices,
            _ => &[],
        }
    }

    /// The option an action addresses, for entity embeddings.
    pub fn choice_for(&self, action: &Action) -> Option<&Choice> {
        let slot = action.arg(slot_key(&action.action_type)?)?;
        self.choices(&action.action_type)
            .get(usize::try_from(slot).ok()?)
    }

    pub fn extra_str(&self, key: &str) -> Option<&str> {
        self.extras.get(key).and_then(Value::as_str)
    }

    pub fn extra_flag(&self, key: &str) -> bool {
        match self.extras.get(key) {
            Some(Value::Bool(flag)) => *flag,
            Some(Value::Number(number)) => number.as_i64() == Some(1),
            Some(Value::String(text)) => text == "1" || text == "true",
            _ => false,
        }
    }

    pub fn is_loading(&self) -> bool {
        self.extra_flag("loading") || self.screen_id == "loading"
    }

    pub fn character(&self) -> Option<&str> {
        self.extra_str("character")
            .or(self.player.character.as_deref())
    }
}

#[derive(Debug, Deserialize)]
struct Frame<T> {
    sequence: i64,
    payload: T,
}

/// Rejects corrupt, duplicate and out-of-order frames (fail closed).
#[derive(Debug, Default)]
pub struct FrameReader {
    last_sequence: Option<i64>,
}

impl FrameReader {
    pub fn accept(&mut self, line: &str) -> Result<Snapshot> {
        let line = line.trim_start_matches('\u{feff}');
        // Legacy payloads with duplicate keys used the final value in the JSON object.
        let frame = match serde_json::from_str::<Frame<Snapshot>>(line) {
            Ok(frame) => frame,
            Err(_) => {
                let raw: Frame<Value> = serde_json::from_str(line)?;
                Frame {
                    sequence: raw.sequence,
                    payload: serde_json::from_value(raw.payload)?,
                }
            }
        };
        if self
            .last_sequence
            .is_some_and(|last| frame.sequence <= last)
        {
            bail!(
                "frame sequence {} not after {:?}",
                frame.sequence,
                self.last_sequence
            );
        }
        frame.payload.validate()?;
        self.last_sequence = Some(frame.sequence);
        Ok(frame.payload)
    }
}
