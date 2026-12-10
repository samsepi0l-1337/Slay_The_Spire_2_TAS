mod common;

use common::*;
use serde_json::json;
use sts2_tas::encode::{
    ACTION_DIM, BAG_LEN, BAGS, STATE_DIM, VOCAB, action_obs, action_token, state_obs, token,
};
use sts2_tas::model::{Agent, NetConfig};
use sts2_tas::snapshot::Action;
use tch::Device;

fn act(kind: &str, args: serde_json::Value) -> Action {
    serde_json::from_value(json!({"action_type": kind, "args": args})).unwrap()
}

#[test]
fn tokens_are_stable_case_insensitive_and_in_range() {
    assert_eq!(token("card", "bash"), token("card", "BASH"));
    assert_ne!(token("card", "BASH"), token("relic", "BASH"));
    for id in ["", "A", "STRIKE_IRONCLAD", "x".repeat(200).as_str()] {
        let t = token("card", id);
        assert!((1..VOCAB).contains(&t));
    }
}

#[test]
fn state_obs_has_fixed_shape_and_raw_observations() {
    let s = combat();
    let obs = state_obs(&s);
    assert_eq!(obs.numeric.len(), STATE_DIM);
    assert_eq!(obs.bags.len(), BAGS * BAG_LEN);
    assert!((obs.numeric[2] - 70.0 / 80.0).abs() < 1e-6);
    assert!(
        obs.bags[..BAG_LEN].iter().filter(|t| **t != 0).count() == 2,
        "hand bag holds the two cards"
    );
    let mut empty = s.clone();
    empty.player.max_hp = 0;
    empty.deck = (0..80).map(|_| s.deck[0].clone()).collect();
    let obs = state_obs(&empty);
    assert_eq!(obs.numeric[2], 0.0);
    assert!(
        obs.bags[BAG_LEN..2 * BAG_LEN].iter().all(|t| *t != 0),
        "deck bag truncates to BAG_LEN"
    );
}

#[test]
fn action_obs_tokens_cover_cards_potions_choices_and_plain_actions() {
    let mut s = combat();
    s.reward_choices =
        serde_json::from_value(json!([{"kind": "card", "id": "INFLAME", "cost": 0}])).unwrap();
    s.shop_choices = serde_json::from_value(
        json!([{"kind": "relic", "id": "ANCHOR", "cost": 150, "affordable": false}]),
    )
    .unwrap();
    let upgraded = state_obs(&s);
    assert_eq!(upgraded.numeric.len(), STATE_DIM);
    let cases = [
        act("play_card", json!({"hand_slot": 0, "target_slot": 0})),
        act("play_card", json!({"hand_slot": 7})),
        act("use_potion", json!({"potion_slot": 0, "target_slot": 0})),
        act("discard_potion", json!({"potion_slot": 3})),
        act("choose_event_option", json!({"choice_slot": 1})),
        act("choose_reward", json!({"choice_slot": 0})),
        act("shop_buy", json!({"item_slot": 0})),
        act("end_turn", json!({})),
    ];
    let tokens: Vec<i64> = cases.iter().map(|a| action_token(&s, a)).collect();
    assert_eq!(tokens[1], 0, "missing hand slot has no entity");
    assert_eq!(tokens[3], 0, "missing potion slot has no entity");
    assert_eq!(tokens[7], token("action", "end_turn"));
    for a in &cases {
        assert_eq!(action_obs(&s, a).numeric.len(), ACTION_DIM);
    }
    let shop = action_obs(&s, &cases[6]);
    assert_eq!(
        shop.numeric[ACTION_DIM - 1],
        0.0,
        "unaffordable entry is flagged"
    );
    assert!((shop.numeric[ACTION_DIM - 2] - 150.0 / 99.0).abs() < 1e-5);
    let target = action_obs(&s, &cases[0]);
    assert_eq!(target.numeric[ACTION_DIM - 7], 1.0, "has target");
    s.player.gold = 0;
    assert_eq!(action_obs(&s, &cases[6]).numeric[ACTION_DIM - 2], 0.0);
}

#[test]
fn agent_scores_only_legal_options_and_round_trips_weights() {
    tch::manual_seed(1);
    let s = combat();
    let state = state_obs(&s);
    let options: Vec<_> = s.valid_actions.iter().map(|a| action_obs(&s, a)).collect();
    let agent = Agent::new(NetConfig::default(), Device::Cpu);
    let (probs, value) = agent.evaluate(&state, &options);
    assert_eq!(probs.len(), options.len());
    assert!((probs.iter().sum::<f32>() - 1.0).abs() < 1e-4);
    assert!(value.is_finite());
    let dir = tempfile::tempdir().unwrap();
    agent.save(dir.path()).unwrap();
    let (loaded, ok) = Agent::load_or_new(dir.path(), NetConfig::default(), Device::Cpu);
    assert!(ok);
    assert_eq!(loaded.evaluate(&state, &options).0, probs);
    std::fs::remove_file(dir.path().join("target.safetensors")).unwrap();
    assert!(
        Agent::load_or_new(dir.path(), NetConfig::default(), Device::Cpu).1,
        "missing target is rebuilt from online weights"
    );
    let (_, fresh) =
        Agent::load_or_new(&dir.path().join("none"), NetConfig::default(), Device::Cpu);
    assert!(!fresh);
    let small = NetConfig {
        hidden: 16,
        ..NetConfig::default()
    };
    assert!(
        !Agent::load_or_new(dir.path(), small, Device::Cpu).1,
        "shape change starts fresh"
    );
}

#[test]
fn ema_moves_target_towards_online_encoder() {
    tch::manual_seed(2);
    let s = combat();
    let state = state_obs(&s);
    let mut agent = Agent::new(NetConfig::default(), Device::Cpu);
    let before = agent.encode_target(&[&state]);
    assert!(
        before.allclose(&agent.encode(&[&state]).detach(), 1e-5, 1e-6, false),
        "target starts as a copy"
    );
    tch::no_grad(|| {
        for (_, mut v) in agent.vs.variables() {
            let shifted = &v + 0.1;
            v.copy_(&shifted);
        }
    });
    agent.update_target(0.5);
    let after = agent.encode_target(&[&state]);
    assert!(!after.allclose(&before, 1e-6, 1e-7, false));
    assert_eq!(agent.device(), Device::Cpu);
}

#[test]
fn defect_orbs_enter_the_context_bag() {
    let mut s = combat();
    let before = state_obs(&s).bags;
    s.player.resources.orbs = vec!["LIGHTNING_ORB".into(), "FROST_ORB".into()];
    let after = state_obs(&s).bags;
    assert_ne!(before, after);
    assert!(after.contains(&token("orb", "FROST_ORB")));
}

#[test]
fn cli_rejects_unknown_subcommand() {
    assert!(sts2_tas::cli::run(["sts2-tas", "fly"].map(String::from).to_vec()).is_err());
}
