//! Snapshot -> network inputs. Every card, relic, potion, power, enemy, map node, rest option and shop
//! entry is a hashed id token that the network embeds; numeric inputs are raw observations only.

use crate::snapshot::{Action, Entity, Power, Snapshot};

pub const VOCAB: i64 = 8192;
pub const BAG_LEN: usize = 48;
pub const BAGS: usize = 8;

pub const ACTION_TYPES: [&str; 11] = [
    "play_card",
    "end_turn",
    "choose_reward",
    "choose_map_node",
    "choose_event_option",
    "choose_rest_option",
    "shop_buy",
    "leave_room",
    "use_potion",
    "discard_potion",
    "shop_remove",
];
pub const PHASES: [&str; 9] = [
    "combat",
    "map",
    "event",
    "card_reward",
    "rest",
    "shop",
    "treasure",
    "terminal",
    "menu",
];
const STATE_SCALARS: usize = 25;
pub const STATE_DIM: usize = STATE_SCALARS + PHASES.len();
pub const ACTION_DIM: usize = ACTION_TYPES.len() + 11;

#[derive(Debug, Clone, PartialEq)]
pub struct StateObs {
    pub numeric: Vec<f32>,
    /// BAGS x BAG_LEN tokens, 0 = padding.
    pub bags: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionObs {
    pub numeric: Vec<f32>,
    pub token: i64,
}

/// FNV-1a over "kind:id" folded into [1, VOCAB).
pub fn token(kind: &str, id: &str) -> i64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in kind
        .bytes()
        .chain(std::iter::once(b':'))
        .chain(id.bytes().map(|b| b.to_ascii_uppercase()))
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    (hash % (VOCAB as u64 - 1)) as i64 + 1
}

fn card_token(card: &Entity) -> i64 {
    if card.upgraded {
        token("card", &format!("{}+", card.id))
    } else {
        token("card", &card.id)
    }
}

fn power_tokens(owner: &str, powers: &[Power]) -> impl Iterator<Item = i64> {
    powers.iter().flat_map(move |power| {
        let bucket = power.amount.clamp(-5, 5);
        [
            token(owner, &power.id),
            token(owner, &format!("{}#{bucket}", power.id)),
        ]
    })
}

fn bag(tokens: impl Iterator<Item = i64>) -> [i64; BAG_LEN] {
    let mut out = [0; BAG_LEN];
    for (slot, token) in out.iter_mut().zip(tokens) {
        *slot = token;
    }
    out
}

fn ratio(value: i64, scale: f32) -> f32 {
    value as f32 / scale
}

pub fn state_obs(s: &Snapshot) -> StateObs {
    let p = &s.player;
    let incoming: i64 = s.enemies.iter().map(|e| e.intent_damage).sum();
    let scalars = [
        ratio(p.hp, 80.0),
        ratio(p.max_hp, 80.0),
        if p.max_hp > 0 {
            p.hp as f32 / p.max_hp as f32
        } else {
            0.0
        },
        ratio(p.energy, 3.0),
        ratio(p.max_energy, 3.0),
        ratio(p.resources.stars, 5.0),
        ratio(p.resources.orb_slots, 10.0),
        ratio(p.resources.osty_hp, 50.0),
        ratio(p.block, 50.0),
        ratio(p.gold, 999.0),
        ratio(s.floor, 50.0),
        ratio(s.act, 3.0),
        ratio(
            s.extras
                .get("ascension")
                .and_then(|v| v.as_i64())
                .unwrap_or(0),
            10.0,
        ),
        ratio(s.enemies.iter().map(|e| e.hp).sum(), 200.0),
        ratio(s.enemies.iter().map(|e| e.block).sum(), 50.0),
        ratio(s.enemies.len() as i64, 5.0),
        ratio(incoming, 50.0),
        ratio((incoming - p.block).max(0), 50.0),
        ratio(s.hand.len() as i64, 10.0),
        ratio(s.draw_pile.len() as i64, 40.0),
        ratio(s.discard_pile.len() as i64, 40.0),
        ratio(s.exhaust_pile.len() as i64, 20.0),
        ratio(s.deck.len() as i64, 40.0),
        ratio(s.relics.len() as i64, 30.0),
        ratio(s.potions.len() as i64, 5.0),
    ];
    let mut numeric = scalars.to_vec();
    numeric.extend(
        PHASES
            .iter()
            .map(|phase| f32::from(u8::from(s.phase == *phase))),
    );
    let context = [
        token("character", s.character().unwrap_or("")),
        token("room", s.extra_str("room").unwrap_or("")),
        token("screen", &s.screen_id),
    ];
    let bags = [
        bag(s.hand.iter().map(card_token)),
        bag(s.deck.iter().map(card_token)),
        bag(s.relics.iter().map(|r| token("relic", &r.id))),
        bag(s.potions.iter().map(|p| token("potion", &p.id))),
        bag(s
            .enemies
            .iter()
            .flat_map(|e| [token("enemy", &e.id), token("intent", &e.intent)])),
        bag(power_tokens("power", &p.powers)),
        bag(s
            .enemies
            .iter()
            .flat_map(|e| power_tokens("enemy_power", &e.powers))),
        bag(context
            .into_iter()
            .chain(p.resources.orbs.iter().map(|o| token("orb", o)))),
    ];
    StateObs {
        numeric,
        bags: bags.as_flattened().to_vec(),
    }
}

/// Entity token for the thing an action acts on.
pub fn action_token(s: &Snapshot, a: &Action) -> i64 {
    let slot = |key: &str| a.arg(key).and_then(|i| usize::try_from(i).ok());
    match a.action_type.as_str() {
        "play_card" => slot("hand_slot")
            .and_then(|i| s.hand.get(i))
            .map_or(0, card_token),
        "use_potion" | "discard_potion" => slot("potion_slot")
            .and_then(|i| s.potions.get(i))
            .map_or(0, |p| token(&a.action_type, &p.id)),
        "choose_event_option" => token("event", &a.arg("choice_slot").unwrap_or(0).to_string()),
        _ => match s.choice_for(a) {
            Some(choice) => token(&format!("{}:{}", a.action_type, choice.kind), &choice.id),
            None => token("action", &a.action_type),
        },
    }
}

pub fn action_obs(s: &Snapshot, a: &Action) -> ActionObs {
    let mut numeric: Vec<f32> = ACTION_TYPES
        .iter()
        .map(|t| f32::from(u8::from(a.action_type == *t)))
        .collect();
    let target = a
        .arg("target_slot")
        .and_then(|i| usize::try_from(i).ok())
        .and_then(|i| s.enemies.get(i));
    let choice = s.choice_for(a);
    let cost = choice.map_or(0, |c| c.cost);
    numeric.extend([
        ratio(a.arg("hand_slot").unwrap_or(0), 10.0),
        ratio(a.arg("target_slot").unwrap_or(0), 5.0),
        ratio(
            a.arg("choice_slot")
                .or(a.arg("node_slot"))
                .or(a.arg("item_slot"))
                .unwrap_or(0),
            10.0,
        ),
        ratio(a.arg("potion_slot").unwrap_or(0), 5.0),
        f32::from(u8::from(target.is_some())),
        target.map_or(0.0, |e| ratio(e.hp, 200.0)),
        target.map_or(0.0, |e| ratio(e.block, 50.0)),
        target.map_or(0.0, |e| ratio(e.intent_damage, 50.0)),
        ratio(cost, 300.0),
        if s.player.gold > 0 {
            (cost as f32 / s.player.gold as f32).min(2.0)
        } else {
            0.0
        },
        f32::from(u8::from(choice.is_none_or(|c| c.enabled && c.affordable))),
    ]);
    ActionObs {
        numeric,
        token: action_token(s, a),
    }
}
