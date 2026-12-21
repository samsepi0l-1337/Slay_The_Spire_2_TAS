use sts2_tas::{
    encode::{ACTION_DIM, ACTION_TYPES, PHASES, STATE_DIM, action_obs, state_obs},
    snapshot::{Action, Snapshot},
};

#[test]
fn state_phase_stays_after_numeric_scalars() {
    for phase in PHASES.into_iter().chain(["unlisted"]) {
        let mut snapshot = Snapshot {
            phase: phase.into(),
            ..Snapshot::default()
        };
        snapshot.player.hp = 40;
        let observed = state_obs(&snapshot).numeric;
        assert_eq!(observed.len(), STATE_DIM);
        assert_eq!(observed[0], 0.5);
        assert_eq!(
            &observed[STATE_DIM - PHASES.len()..],
            &PHASES.map(|name| if name == phase { 1.0 } else { 0.0 })
        );
    }
}

#[test]
fn action_kind_stays_before_slot_features() {
    for kind in ACTION_TYPES.into_iter().chain(["unlisted"]) {
        let action = Action {
            action_type: kind.into(),
            args: [("hand_slot".into(), 5)].into(),
        };
        let observed = action_obs(&Snapshot::default(), &action).numeric;
        assert_eq!(observed.len(), ACTION_DIM);
        assert_eq!(observed[ACTION_TYPES.len()], 0.5);
        assert_eq!(
            &observed[..ACTION_TYPES.len()],
            &ACTION_TYPES.map(|name| if name == kind { 1.0 } else { 0.0 })
        );
    }
}
