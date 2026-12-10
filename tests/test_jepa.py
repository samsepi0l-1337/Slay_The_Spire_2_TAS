import json
from pathlib import Path

import torch

from sts2_tas.jepa import Jepa
from sts2_tas.live import run_live
from sts2_tas.qstar import QStarPolicy
from sts2_tas.qstar_features import ACTION_DIM, FEATURE_DIM, LATENT_DIM, STATE_DIM, action_vector, feature_vector, state_vector
from sts2_tas.telemetry_schema import TelemetrySnapshot

FIXTURE = Path(__file__).parent / "fixtures" / "telemetry-combat.json"


def snapshot(**changes: object) -> TelemetrySnapshot:
    data = json.loads(FIXTURE.read_text())
    data.update(changes)
    return TelemetrySnapshot.from_dict(data)


def event(floor: int) -> TelemetrySnapshot:
    data = json.loads(FIXTURE.read_text())
    data.update(phase="event", screen_id="event", enemies=[], floor=floor, event_choices=[{"id": "x"}])
    data["valid_actions"] = [{"action_type": "choose_event_option", "args": {"choice_slot": 0}}]
    return TelemetrySnapshot.from_dict(data)


def test_feature_vector_is_state_then_action() -> None:
    state = snapshot()
    action = state.valid_actions[0]
    assert STATE_DIM + ACTION_DIM == FEATURE_DIM
    assert feature_vector(state, action) == state_vector(state) + action_vector(state, action)


def test_jepa_latent_prediction_loss_drops_and_ema_target_tracks_encoder() -> None:
    torch.manual_seed(0)
    jepa = Jepa()
    state = snapshot()
    action = state.valid_actions[0]
    following = snapshot(floor=state.floor + 1)
    target_before = [p.clone() for p in jepa.target.parameters()]
    first = jepa.update(state, action, following)
    for _ in range(200):
        last = jepa.update(state, action, following)
    assert last < first
    assert jepa.updates == 201
    assert any(not torch.equal(a, b) for a, b in zip(target_before, jepa.target.parameters()))
    assert jepa.embed(state).shape == (LATENT_DIM,)


def test_qstar_artifact_round_trips_jepa_state(tmp_path: Path) -> None:
    policy = QStarPolicy()
    state = snapshot()
    action = state.valid_actions[0]
    policy.update(state, action, 1.0, snapshot(floor=2), False)
    for name in ("qstar.json", "qstar.pt"):
        path = tmp_path / name
        policy.save(path)
        loaded = QStarPolicy.load(path)
        assert loaded.jepa.updates == 1
        assert torch.allclose(loaded.jepa.embed(state), policy.jepa.embed(state))
        assert loaded.q_value(state, action) == policy.q_value(state, action)


def test_qstar_artifact_without_jepa_state_starts_fresh_jepa(tmp_path: Path) -> None:
    path = tmp_path / "legacy.json"
    QStarPolicy().save(path)
    artifact = json.loads(path.read_text())
    del artifact["jepa_state"]
    path.write_text(json.dumps(artifact))
    assert QStarPolicy.load(path).jepa.updates == 0


def test_run_live_trains_jepa_on_non_combat_transitions(tmp_path: Path) -> None:
    result = run_live(
        iter([event(1), event(2), event(3)]),
        tmp_path / "qstar.json",
        tmp_path / "live.jsonl",
        send_command=lambda _action: None,
        search_depth=0,
        max_steps=10,
    )
    assert result["updates"] == 0
    assert result["jepa_updates"] == 2
