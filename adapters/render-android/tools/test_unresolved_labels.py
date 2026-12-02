#!/usr/bin/env python3
"""Integration test for Android unresolved-declaration labels.

A node with an unresolved declaration must receive the shared dashed outline and
count badge, while hiding those labels must leave every exported frame unchanged.
This is an explicit emulator opt-in, never a default-path behavior.
"""
import importlib.util
import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import check

_CAPTURE_SPEC = importlib.util.spec_from_file_location("capture_expanded", Path(__file__).with_name("capture-expanded.py"))
capture_expanded = importlib.util.module_from_spec(_CAPTURE_SPEC)
_CAPTURE_SPEC.loader.exec_module(capture_expanded)

ROOT = Path(__file__).resolve().parents[3]
FIXTURE = ROOT / "adapters/render-android/fixtures/cells.json"
ISSUE_ORANGE = "#d97706"


def orange_count(path, x0, y0, x1, y1):
    width, height, rows = check.parse_png(path.read_bytes())
    channels = 4 if len(rows[0]) == width * 4 else 3
    count = 0
    for y in range(y0, min(y1, height)):
        for x in range(x0, min(x1, width)):
            if check.rgb_close(check.pixel(rows, channels, x, y), ISSUE_ORANGE, 8):
                count += 1
    return count


def main():
    with tempfile.TemporaryDirectory(prefix="dui-android-unresolved-labels-") as tmp:
        tmp_path = Path(tmp)
        jobs = []
        for enabled in (True, False):
            label = "on" if enabled else "off"
            jobs.append({
                "name": f"cell-0015-labels-{label}",
                "model": str(FIXTURE),
                "component": "cell-0015",
                "png": str(tmp_path / f"{label}.png"),
                "frames": str(tmp_path / f"{label}.frames.json"),
                "unresolvedLabels": enabled,
            })
        capture_expanded.render_jobs(jobs)
        frames_on = json.loads((tmp_path / "on.frames.json").read_text())
        frames_off = json.loads((tmp_path / "off.frames.json").read_text())
        if frames_on != frames_off:
            raise AssertionError(f"frame geometry changed when unresolved labels were hidden: {frames_on} vs {frames_off}")
        target = next((row for row in frames_on if row["id"] == "n0015-target"), None)
        if target is None:
            raise AssertionError("missing n0015-target frame")
        if target.get("issueCount", 0) < 1:
            raise AssertionError(f"n0015-target does not report its unresolved declaration: {target}")
        x0 = max(2, int(target["x"]) + 2)
        y0 = max(2, int(target["y"]) + 2)
        x1 = int(target["x"] + target["width"])
        y1 = int(target["y"] + target["height"]) + 3
        target_on = orange_count(tmp_path / "on.png", x0, y0, x1, y1)
        target_off = orange_count(tmp_path / "off.png", x0, y0, x1, y1)
        if target_on < 10:
            raise AssertionError(f"unresolved target has no visible dashed outline/badge pixels (count {target_on})")
        if target_off != 0:
            raise AssertionError(f"unresolved marker pixels remain visible with labels off (count {target_off})")
    print("Android unresolved-label checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
