from __future__ import annotations

import copy
from typing import Any

import torch

from sts2_tas.qstar_features import ACTION_DIM, HIDDEN_SIZE, LATENT_DIM, STATE_DIM, action_vector, state_vector
from sts2_tas.telemetry_schema import MacroAction, TelemetrySnapshot

DEFAULT_JEPA_LR = 0.05
DEFAULT_EMA = 0.99


def _mlp(input_size: int, output_size: int) -> torch.nn.Sequential:
    return torch.nn.Sequential(
        torch.nn.Linear(input_size, HIDDEN_SIZE),
        torch.nn.ReLU(),
        torch.nn.Linear(HIDDEN_SIZE, output_size),
    )


class Jepa:
    """Action-conditioned JEPA: predict the EMA target embedding of s' from the online embedding of s and a.

    The loss lives in latent space (no snapshot reconstruction); the stop-gradient EMA target plus the
    predictor prevent collapse as in BYOL/I-JEPA. Q* reads `embed(s)` as extra input features.
    """

    def __init__(self, lr: float = DEFAULT_JEPA_LR, ema: float = DEFAULT_EMA) -> None:
        self.ema = ema
        self.updates = 0
        self.encoder = _mlp(STATE_DIM, LATENT_DIM)
        self.predictor = _mlp(LATENT_DIM + ACTION_DIM, LATENT_DIM)
        self.target = copy.deepcopy(self.encoder).requires_grad_(False)
        self._optimizer = torch.optim.SGD([*self.encoder.parameters(), *self.predictor.parameters()], lr=lr)

    def embed(self, snapshot: TelemetrySnapshot) -> torch.Tensor:
        with torch.no_grad():
            return self.encoder(_state(snapshot))

    def update(self, snapshot: TelemetrySnapshot, action: MacroAction, next_snapshot: TelemetrySnapshot) -> float:
        predicted = self.predictor(torch.cat([self.encoder(_state(snapshot)), _action(snapshot, action)]))
        with torch.no_grad():
            target = self.target(_state(next_snapshot))
        loss = torch.nn.functional.mse_loss(predicted, target)
        self._optimizer.zero_grad()
        loss.backward()
        self._optimizer.step()
        with torch.no_grad():
            for online, ema in zip(self.encoder.parameters(), self.target.parameters()):
                ema.mul_(self.ema).add_(online, alpha=1.0 - self.ema)
        self.updates += 1
        return float(loss.item())

    def state_dict(self) -> dict[str, Any]:
        return {
            "updates": self.updates,
            "encoder": self.encoder.state_dict(),
            "predictor": self.predictor.state_dict(),
            "target": self.target.state_dict(),
        }

    def load_state_dict(self, state: dict[str, Any]) -> None:
        for name in ("encoder", "predictor", "target"):
            getattr(self, name).load_state_dict({key: torch.as_tensor(value, dtype=torch.float32) for key, value in state[name].items()})
        self.updates = int(state.get("updates", 0))


def _state(snapshot: TelemetrySnapshot) -> torch.Tensor:
    return torch.tensor(state_vector(snapshot), dtype=torch.float32)


def _action(snapshot: TelemetrySnapshot, action: MacroAction) -> torch.Tensor:
    return torch.tensor(action_vector(snapshot, action), dtype=torch.float32)
