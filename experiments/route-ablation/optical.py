"""Render system font optical-size controls in the existing Mac GPUI window probe."""

import sys
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

out, stage, file = map(Path, sys.argv[1:4])
runner = Path(__file__).resolve().parents[1] / "gpui-native/run.py"
for value in map(int, sys.argv[4:] or [17, 28, 20, 21, 22]):
    directory = out / f"optical-{value}"
    directory.mkdir(exist_ok=True)
    for link in ["target", "capture"]:
        if not (directory / link).exists():
            (directory / link).symlink_to(stage / link)
    font = directory / "font.ttf"
    instantiateVariableFont(TTFont(file), {"opsz": value}, inplace=True).save(font)
    sys.argv = ["run.py", str(directory), str(font)]
    scope = {"__file__": str(runner)}
    exec(runner.read_text().split("for mode in modes:")[0], scope)
    for w, h in [(390, 844), (1440, 920)]:
        scope["run_case"]("cosmic", "ios", w, h, "Stack")
