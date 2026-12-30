//! Property tests: each block pins an invariant (or a past bug) over generated inputs.
mod common;

use common::{combat, game_over, loading, map, victory};
use proptest::prelude::*;
use rand::RngCore;
use sts2_tas::curriculum::{CHARACTERS, Curriculum, parse_characters};
use sts2_tas::encode::{BAG_LEN, BAGS, STATE_DIM, VOCAB, action_obs, state_obs, token};
use sts2_tas::outcome::RewardTracker;
use sts2_tas::ppo::{gae, sample};
use sts2_tas::snapshot::{Action, FrameReader, Snapshot, slot_key};

/// Draws 0.0 every time: the lowest edge of the sampler.
struct Zero;
impl RngCore for Zero {
    fn next_u32(&mut self) -> u32 {
        0
    }
    fn next_u64(&mut self) -> u64 {
        0
    }
    fn fill_bytes(&mut self, dst: &mut [u8]) {
        dst.fill(0);
    }
}

fn probs() -> impl Strategy<Value = Vec<f32>> {
    prop::collection::vec(prop_oneof![Just(0.0f32), 0.001f32..1.0], 1..12)
        .prop_filter("some mass", |p| p.iter().any(|v| *v > 0.0))
}

proptest! {
    /// Found counterexample: a zero draw picked a leading zero-probability option.
    #[test]
    fn sample_never_picks_a_zero_probability_option(p in probs(), seed in any::<u64>()) {
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
        for index in [sample(&p, &mut rng), sample(&p, &mut Zero)] {
            prop_assert!(index < p.len());
            prop_assert!(p[index] > 0.0, "picked {index} of {p:?}");
        }
    }

    /// Returns are advantages + values, and nothing after a terminal step leaks into earlier advantages.
    #[test]
    fn gae_is_cut_at_terminal_steps(
        steps in prop::collection::vec((-2.0f32..2.0, -2.0f32..2.0, -2.0f32..2.0, any::<bool>()), 1..40),
        cut in any::<prop::sample::Index>(),
        noise in -5.0f32..5.0,
    ) {
        let (r, v, n, d): (Vec<f32>, Vec<f32>, Vec<f32>, Vec<bool>) = split(&steps);
        let (adv, ret) = gae(&r, &v, &n, &d, 0.99, 0.95);
        for t in 0..r.len() {
            // |delta| <= 2 + .99 * 2 + 2. Terminal cuts only reduce this bound.
            prop_assert!(adv[t].abs() <= 5.98 / (1.0 - 0.99 * 0.95) + 1e-4);
            prop_assert!((ret[t] - adv[t] - v[t]).abs() < 1e-4);
        }
        let mut done = d.clone();
        let c = cut.index(r.len());
        done[c] = true;
        let (before, _) = gae(&r, &v, &n, &done, 0.99, 0.95);
        let mut later = r.clone();
        later[c + 1..].iter_mut().for_each(|x| *x += noise);
        let (after, _) = gae(&later, &v, &n, &done, 0.99, 0.95);
        prop_assert_eq!(&before[..=c], &after[..=c]);
    }

    /// parse_characters yields a non-empty list of known characters, or an error (Curriculum::current needs one).
    #[test]
    fn parsed_characters_are_known_and_non_empty(text in "[A-Za-z, ]{0,40}") {
        if let Ok(names) = parse_characters(&text) {
            prop_assert!(!names.is_empty());
            prop_assert!(names.iter().all(|n| CHARACTERS.contains(&n.as_str())));
        }
    }

    #[test]
    fn resume_after_preserves_rotation_and_stats(
        names in prop::collection::vec(prop::sample::select(CHARACTERS.to_vec()), 0..12),
        start in any::<prop::sample::Index>(),
    ) {
        let mut rotation = Curriculum::new(names.iter().map(|name| name.to_string()).collect());
        if !names.is_empty() {
            rotation.index = start.index(names.len());
            rotation.finish(7, 1, true);
        }
        for last in CHARACTERS.into_iter().chain(["UNKNOWN"]) {
            let mut resumed = rotation.clone();
            resumed.resume_after(last);
            let expected = match names.iter().position(|&name| name == last) {
                Some(i) if i + 1 == names.len() => 0,
                Some(i) => i + 1,
                None => rotation.index,
            };
            prop_assert_eq!(resumed.index, expected);
            prop_assert!(names.is_empty() || resumed.index < names.len());
            prop_assert_eq!(&resumed.characters, &rotation.characters);
            prop_assert_eq!(&resumed.stats, &rotation.stats);
        }
    }

    /// c030d23/4aadd42: a locked request falling back to another character never leaves the rotation.
    #[test]
    fn curriculum_keeps_requests_and_a_valid_index(
        start in prop::sample::subsequence(CHARACTERS.to_vec(), 1..=5),
        ops in prop::collection::vec((any::<bool>(), 0usize..6, any::<bool>()), 0..40),
    ) {
        let requested: Vec<String> = start.iter().map(|c| c.to_string()).collect();
        let mut c = Curriculum::new(requested.clone());
        for (finish, who, cleared) in ops {
            if finish {
                c.finish(10, 1, cleared);
            } else {
                let actual = CHARACTERS.get(who).copied().unwrap_or("MODDED");
                let changed = c.current() != actual;
                prop_assert_eq!(c.retarget(actual), changed);
                prop_assert_eq!(c.current(), actual);
            }
            prop_assert!(c.index < c.characters.len());
            prop_assert!(requested.iter().all(|r| c.characters.contains(r)));
            prop_assert!(c.characters.iter().all(|k| c.stats.contains_key(k)));
            let mut unique = c.characters.clone();
            unique.sort();
            unique.dedup();
            prop_assert_eq!(unique.len(), c.characters.len());
            prop_assert_eq!(c.all_cleared(), c.stats.values().all(|s| s.clears > 0));
        }
    }

    /// Loading frames are transparent, a run scores at most one terminal outcome, and rewards only flow in a run.
    #[test]
    fn reward_tracker_is_loading_transparent_and_scores_each_run_once(
        script in prop::collection::vec(0usize..7, 0..60),
        loads in prop::collection::vec(any::<bool>(), 60),
    ) {
        let plain: Vec<Snapshot> = script.iter().map(|k| frame(*k)).collect();
        let mut padded = Vec::new();
        for (s, extra) in plain.iter().zip(&loads) {
            if *extra {
                padded.push(loading());
            }
            padded.push(s.clone());
        }
        let outcomes = |frames: &[Snapshot]| {
            let mut t = RewardTracker::default();
            frames.iter().filter_map(|s| {
                let o = t.observe(s);
                (!s.is_loading()).then_some((o.reward, o.done, o.cleared))
            }).collect::<Vec<_>>()
        };
        let a = outcomes(&plain);
        prop_assert_eq!(&a, &outcomes(&padded));
        let mut t = RewardTracker::default();
        let mut started_since_done = false;
        for s in &plain {
            let active = !t.run_over();
            let o = t.observe(s);
            started_since_done |= !t.run_over() || o.done;
            if o.done {
                prop_assert!(started_since_done, "second terminal outcome without a new run");
                started_since_done = false;
            }
            if o.reward != 0.0 && !o.done {
                prop_assert!(active, "combat reward outside a run");
            }
        }
    }

    /// Any snapshot that validates has every action slot inside its list, and encodes to fixed shapes.
    #[test]
    fn validated_snapshots_index_in_range_and_encode(
        hand in 0usize..60, potions in 0usize..5, enemies in 0usize..4, nodes in 0usize..4,
        actions in prop::collection::vec((0usize..12, -2i64..70, prop::option::of(-2i64..5)), 0..8),
    ) {
        let s = snapshot(hand, potions, enemies, nodes, &actions);
        if s.validate().is_ok() {
            for a in &s.valid_actions {
                if let Some(key) = slot_key(&a.action_type).filter(|k| !k.is_empty()) {
                    let slot = a.arg(key).unwrap();
                    prop_assert!(slot >= 0);
                    if a.action_type == "choose_map_node" {
                        prop_assert!(s.choice_for(a).is_some());
                    }
                }
                prop_assert_eq!(action_obs(&s, a).numeric.len(), sts2_tas::encode::ACTION_DIM);
            }
        }
        let obs = state_obs(&s);
        prop_assert_eq!(obs.numeric.len(), STATE_DIM);
        prop_assert_eq!(obs.bags.len(), BAGS * BAG_LEN);
        prop_assert!(obs.numeric.iter().all(|x| x.is_finite()));
    }

    /// Frames are accepted only in strictly increasing order; a rejected frame does not advance the reader.
    #[test]
    fn frame_reader_accepts_strictly_increasing_sequences(seqs in prop::collection::vec(-5i64..20, 1..30)) {
        let mut reader = FrameReader::default();
        let mut last: Option<i64> = None;
        let fixture = combat();
        let line = |n| common::frame_line(n, &fixture);
        for n in seqs {
            let ok = reader.accept(&line(n)).is_ok();
            prop_assert_eq!(ok, last.is_none_or(|l| n > l));
            if ok {
                last = Some(n);
            }
        }
    }

    /// Hashed tokens stay inside the embedding table, never hit padding, and ignore id case.
    #[test]
    fn tokens_stay_in_vocab(kind in "[a-z]{0,8}", id in "\\PC{0,24}") {
        let t = token(&kind, &id);
        prop_assert!((1..VOCAB).contains(&t));
        prop_assert_eq!(t, token(&kind, &id.to_ascii_lowercase()));
    }
}

fn split(steps: &[(f32, f32, f32, bool)]) -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<bool>) {
    (
        steps.iter().map(|s| s.0).collect(),
        steps.iter().map(|s| s.1).collect(),
        steps.iter().map(|s| s.2).collect(),
        steps.iter().map(|s| s.3).collect(),
    )
}

fn frame(kind: usize) -> Snapshot {
    match kind {
        0 => combat(),
        1 => map(3),
        2 => game_over(),
        3 => victory(),
        4 => {
            let mut s = combat();
            s.extras.insert("room".into(), serde_json::json!("boss"));
            s
        }
        5 => {
            let mut s = combat();
            s.phase = "terminal".into();
            s.player.hp = 0;
            s
        }
        _ => common::screen(
            "event",
            "event",
            "event_choices",
            serde_json::json!([]),
            serde_json::json!([]),
        ),
    }
}

const TYPES: [&str; 12] = [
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
    "bogus",
];

fn snapshot(
    hand: usize,
    potions: usize,
    enemies: usize,
    nodes: usize,
    actions: &[(usize, i64, Option<i64>)],
) -> Snapshot {
    let mut s = combat();
    s.hand = vec![Default::default(); hand];
    s.potions = vec![Default::default(); potions];
    s.enemies = vec![Default::default(); enemies];
    s.map_choices = vec![Default::default(); nodes];
    s.valid_actions = actions
        .iter()
        .map(|(k, slot, target)| {
            let action_type = TYPES[*k].to_string();
            let mut args = std::collections::BTreeMap::new();
            if let Some(key) = slot_key(&action_type).filter(|k| !k.is_empty()) {
                args.insert(key.to_string(), *slot);
            }
            if let Some(t) = target {
                args.insert("target_slot".to_string(), *t);
            }
            Action { action_type, args }
        })
        .collect();
    s
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// The batched PPO epoch scores padded option sets exactly like the per-state forward pass.
    #[test]
    fn batched_logits_match_per_state_logits(widths in prop::collection::vec(1usize..6, 1..6), seed in any::<u64>()) {
        use sts2_tas::encode::{ACTION_DIM, ActionObs};
        use sts2_tas::model::{Agent, NetConfig};
        let agent = Agent::new(NetConfig::default(), tch::Device::Cpu);
        let state = state_obs(&combat());
        let sets: Vec<Vec<ActionObs>> = widths.iter().enumerate().map(|(b, w)| {
            (0..*w).map(|i| ActionObs {
                numeric: (0..ACTION_DIM).map(|j| ((seed as usize % 11 + b * 7 + i * 3 + j) % 11) as f32 / 11.0).collect(),
                token: ((seed as usize % (VOCAB as usize - 1) + b + i) % (VOCAB as usize - 1)) as i64 + 1,
            }).collect()
        }).collect();
        let states: Vec<_> = sets.iter().map(|_| &state).collect();
        tch::no_grad(|| {
            let z = agent.encode(&states);
            let refs: Vec<&[ActionObs]> = sets.iter().map(Vec::as_slice).collect();
            let (options, legal) = agent.padded_options(&refs);
            let batched = agent.batch_logits(&z, &options);
            let probs = batched.masked_fill(&legal.logical_not(), -1e9).softmax(-1, tch::Kind::Float);
            for (b, set) in sets.iter().enumerate() {
                let mass: Vec<f32> = Vec::try_from(probs.get(b as i64)).unwrap();
                assert!(mass[set.len()..].iter().all(|p| *p == 0.0));
                assert!((mass[..set.len()].iter().sum::<f32>() - 1.0).abs() < 1e-5);
                let one: Vec<&ActionObs> = set.iter().collect();
                let single = agent.logits(&z.get(b as i64), &agent.options(&one));
                let row = batched.get(b as i64).narrow(0, 0, set.len() as i64);
                let gap = (row - single).abs().max().double_value(&[]);
                assert!(gap < 1e-4, "row {b} differs by {gap}");
                assert_eq!(legal.get(b as i64).sum(tch::Kind::Int64).int64_value(&[]), set.len() as i64);
            }
        });
    }
}
