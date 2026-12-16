"""Replay the retired Python menu detector with a full git history and Pillow."""

from itertools import permutations, product
from pathlib import Path
import subprocess
import sys
import tempfile

from PIL import Image

revision = "f28b1e3bb576fb9de0f8e5849dbf1cf3514d9365"


def source(path):
    return subprocess.check_output(["git", "show", f"{revision}:{path}"])


with tempfile.TemporaryDirectory() as directory:
    package = Path(directory, "sts2_tas")
    package.mkdir()
    for module in ["__init__", "cv_calibration", "live_state", "ml_entities", "ml_schema", "recognition", "runtime", "schema"]:
        path = package / f"{module}.py"
        path.write_bytes(source(f"src/sts2_tas/{path.name}"))
    sys.path.insert(0, directory)
    from sts2_tas.recognition import OcrToken, parse_ocr_tokens
    from sts2_tas.runtime import capture_screen

    screen = Path(directory, "menu.png")
    size = (1920, 1080)
    Image.new("RGB", size).save(screen)

    def menu(tokens, expected):
        result = parse_ocr_tokens(screen, list(tokens), size)
        assert result.kind == "main_menu", (tokens, result.kind)
        assert [option.kind for option in result.options] == [expected], result.options

    for fragment, confidence, offset in product(["Ag", "글", "싱글"], [0.6, 0.99], [-30, 0, 30]):
        left = OcrToken(text=fragment, box=(693, 690 + offset, 756, 720 + offset), confidence=confidence)
        right = OcrToken(text="플레이", box=(766, 690, 846, 720), confidence=confidence)
        for pair in permutations((left, right)):
            menu(pair, "select_single_player")
    for word in ["계속", "Continue", "resume"]:
        menu([OcrToken(text=word, box=(700, 650, 850, 720), confidence=0.99)], "continue_run")

    for failure in [OSError, PermissionError]:
        def unavailable():
            raise failure()

        try:
            capture_screen(screen, grabber=unavailable)
        except RuntimeError as error:
            assert "scheduled-task" in str(error) and "--capture-fixture" in str(error)
        else:
            raise AssertionError("capture failure was swallowed")

    assert source(".python-version").decode().strip() == "3.14.5"
    print("36 split menus, 3 continue aliases, 2 capture failures and the interpreter pin passed")
