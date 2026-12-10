from __future__ import annotations

import json
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from sts2_tas.telemetry_schema import TelemetrySnapshot

# CharacterModel.Id.Entry values in STS2 v0.107.1 (sts2.dll MegaCrit.Sts2.Core.Models.Characters).
CHARACTERS = ("IRONCLAD", "SILENT", "DEFECT", "REGENT", "NECROBINDER")


def parse_characters(text: str) -> tuple[str, ...]:
    if text.strip().lower() == "all":
        return CHARACTERS
    names = tuple(part.strip().upper() for part in text.split(",") if part.strip())
    unknown = [name for name in names if name not in CHARACTERS]
    if not names or unknown:
        raise ValueError(f"unknown characters: {unknown or text!r}; expected {', '.join(CHARACTERS)} or all")
    return names


def character_model_path(base: Path, character: str) -> Path:
    return base.with_name(f"{base.stem}-{character.lower()}{base.suffix}")


def character_control(character: str) -> dict[str, str]:
    return {"character": character}


def run_started(snapshot: TelemetrySnapshot) -> bool:
    return snapshot.phase == "combat" or snapshot.extras.get("ui") == "map"


def run_finished(snapshot: TelemetrySnapshot, cleared: bool) -> bool:
    return cleared or snapshot.extras.get("ui") == "game_over"


@dataclass
class CharacterCurriculum:
    characters: tuple[str, ...]
    index: int = 0
    run_open: bool = False
    stats: dict[str, dict[str, int]] = field(default_factory=dict)

    def __post_init__(self) -> None:
        for name in self.characters:
            self.stats.setdefault(name, {"runs": 0, "clears": 0, "best_floor": 0, "best_act": 0})

    @property
    def current(self) -> str:
        return self.characters[self.index]

    def observe(self, snapshot: TelemetrySnapshot, cleared: bool) -> bool:
        if run_started(snapshot):
            self.run_open = True
        if not self.run_open or not run_finished(snapshot, cleared):
            return False
        self._record(snapshot, cleared)
        return True

    def all_cleared(self) -> bool:
        return all(self.stats[name]["clears"] > 0 for name in self.characters)

    def summary(self) -> dict[str, Any]:
        return {"current": self.current, "stats": json.loads(json.dumps(self.stats))}

    def _record(self, snapshot: TelemetrySnapshot, cleared: bool) -> None:
        entry = self.stats[self.current]
        entry["runs"] += 1
        entry["clears"] += int(cleared)
        entry["best_floor"] = max(entry["best_floor"], snapshot.floor)
        entry["best_act"] = max(entry["best_act"], snapshot.act)
        self.run_open = False
        self.index = (self.index + 1) % len(self.characters)
