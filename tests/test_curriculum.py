import json
from io import StringIO
from pathlib import Path

import pytest

from sts2_tas.cli import main
from sts2_tas.curriculum import (
    CHARACTERS,
    CharacterCurriculum,
    character_control,
    character_model_path,
    parse_characters,
)
from sts2_tas.live import control_sender, run_live
from sts2_tas.telemetry_schema import TelemetrySnapshot

FIXTURE = Path(__file__).parent / "fixtures" / "telemetry-combat.json"


def combat(**changes: object) -> TelemetrySnapshot:
    data = json.loads(FIXTURE.read_text())
    data.update(changes)
    return TelemetrySnapshot.from_dict(data)


def overlay(ui: str, floor: int = 5, act: int = 1, **extras: object) -> TelemetrySnapshot:
    data = json.loads(FIXTURE.read_text())
    data.update(phase="event", screen_id="event", enemies=[], floor=floor, act=act, event_choices=[{"id": "x"}])
    data["valid_actions"] = [{"action_type": "choose_event_option", "args": {"choice_slot": 0}}]
    data["extras"] = {"ui": ui, **extras}
    return TelemetrySnapshot.from_dict(data)


def test_parse_characters_accepts_all_and_lists_and_rejects_unknown() -> None:
    assert parse_characters("all") == CHARACTERS
    assert parse_characters(" silent , Defect ") == ("SILENT", "DEFECT")
    with pytest.raises(ValueError):
        parse_characters("watcher")
    with pytest.raises(ValueError):
        parse_characters(" , ")


def test_character_model_path_and_control() -> None:
    assert character_model_path(Path("models/qstar-live.json"), "REGENT") == Path("models/qstar-live-regent.json")
    assert character_control("SILENT") == {"character": "SILENT"}


def test_curriculum_records_once_per_run_and_rotates() -> None:
    curriculum = CharacterCurriculum(("IRONCLAD", "SILENT"))
    assert curriculum.observe(overlay("game_over"), cleared=False) is False
    assert curriculum.observe(overlay("map"), cleared=False) is False
    assert curriculum.observe(overlay("game_over", floor=9, act=2), cleared=False) is True
    assert curriculum.observe(overlay("game_over"), cleared=False) is False
    assert curriculum.current == "SILENT"
    assert curriculum.observe(combat(), cleared=False) is False
    assert curriculum.observe(overlay("victory", floor=50, act=3), cleared=True) is True
    assert curriculum.current == "IRONCLAD"
    assert curriculum.all_cleared() is False
    summary = curriculum.summary()
    assert summary["stats"]["IRONCLAD"] == {"runs": 1, "clears": 0, "best_floor": 9, "best_act": 2}
    assert summary["stats"]["SILENT"] == {"runs": 1, "clears": 1, "best_floor": 50, "best_act": 3}


def test_run_live_rotates_characters_with_per_character_models(tmp_path: Path) -> None:
    controls: list[dict[str, str]] = []
    frames = [
        combat(),
        combat(),
        overlay("game_over", floor=7),
        overlay("map"),
        overlay("victory", floor=50, act=3, victory=True),
        overlay("map"),
        overlay("victory", floor=50, act=3, victory=True),
    ]
    result = run_live(
        iter(frames),
        tmp_path / "qstar.json",
        tmp_path / "live.jsonl",
        send_command=lambda _action: None,
        search_depth=0,
        max_steps=100,
        until_clear=True,
        characters=("IRONCLAD", "SILENT"),
        send_control=controls.append,
    )
    assert controls == [{"character": "IRONCLAD"}, {"character": "SILENT"}, {"character": "IRONCLAD"}]
    assert result["cleared"] is True
    assert result["characters"]["stats"]["IRONCLAD"]["runs"] == 2
    assert result["characters"]["stats"]["SILENT"]["clears"] == 1
    assert (tmp_path / "qstar-ironclad.json").exists()
    assert (tmp_path / "qstar-silent.json").exists()


def test_run_live_without_characters_keeps_single_model(tmp_path: Path) -> None:
    result = run_live(iter([combat()]), tmp_path / "qstar.json", tmp_path / "live.jsonl", search_depth=0)
    assert result["characters"] is None
    assert result["model"] == str(tmp_path / "qstar.json")


def test_control_sender_writes_json_line_only_when_executing() -> None:
    stream = StringIO()
    assert control_sender(stream, execute=False) is None
    send = control_sender(stream, execute=True)
    assert send is not None
    send({"character": "DEFECT"})
    assert json.loads(stream.getvalue()) == {"character": "DEFECT"}


def test_cli_rejects_unknown_character_before_connecting() -> None:
    with pytest.raises(ValueError):
        main(["run-live", "--transport", "bogus:x", "--model", "m.json", "--output", "o.jsonl", "--characters", "watcher"])


def test_run_live_cli_sends_character_control_over_tcp_e2e(tmp_path: Path, capsys) -> None:
    import socket
    import threading

    listener = socket.socket()
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    port = listener.getsockname()[1]
    received: list[str] = []

    def serve() -> None:
        conn, _ = listener.accept()
        reader = conn.makefile("r", encoding="utf-8")
        received.append(reader.readline())
        conn.sendall((json.dumps({"sequence": 1, "payload": combat().to_dict()}) + "\n").encode("utf-8"))
        received.append(reader.readline())
        conn.close()

    thread = threading.Thread(target=serve, daemon=True)
    thread.start()
    args = ["run-live", "--transport", f"tcp:127.0.0.1:{port}", "--model", str(tmp_path / "q.json")]
    args += ["--output", str(tmp_path / "o.jsonl"), "--search-depth", "0", "--characters", "silent", "--execute"]
    assert main(args) == 0
    thread.join(timeout=5)
    listener.close()
    assert json.loads(received[0]) == {"character": "SILENT"}
    assert json.loads(received[1])["action"]["action_type"] in {"play_card", "end_turn"}
    result = json.loads(capsys.readouterr().out)
    assert result["characters"]["current"] == "SILENT"
    assert result["model"].endswith("q-silent.json")
