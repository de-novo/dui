#!/usr/bin/env python3
"""Shared-layout viewport-origin proof for long Android documents.

A document taller than the capture viewport must still paint from y=0. Nested boxes
that are taller than their parents must keep their shared-layout coordinates instead
of being centered by Compose constraint coercion. This is explicit emulator tooling.
"""
import importlib.util
import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from check import parse_png, pixel

_CAPTURE_SPEC = importlib.util.spec_from_file_location("capture_expanded", Path(__file__).with_name("capture-expanded.py"))
capture_expanded = importlib.util.module_from_spec(_CAPTURE_SPEC)
_CAPTURE_SPEC.loader.exec_module(capture_expanded)

FONT = {"family": "sans-serif", "size": 20, "weight": 400, "italic": False, "letterSpacing": 0}


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, separators=(",", ":")))


def text_line(text):
    return {
        "line": 0,
        "text": text,
        "nodeId": None,
        "x": 0,
        "y": 0,
        "width": 250,
        "height": 24,
        "baseline": 20,
        "style": {"font": FONT, "lineHeight": 24, "whiteSpace": "nowrap"},
    }


def box(node_id, x, y, width, height, text=None, children=None):
    return {
        "id": node_id,
        "kind": "element",
        "tag": "div",
        "x": x,
        "y": y,
        "width": width,
        "height": height,
        "unresolved": [],
        "textLines": [text_line(text)] if text else [],
        "children": children or [],
    }


def dark_pixels(rows, channels, width, height, x0, y0, x1, y1):
    count = 0
    for yy in range(y0, min(y1, height)):
        for xx in range(x0, min(x1, width)):
            red, green, blue = pixel(rows, channels, xx, yy)[:3]
            if red < 180 or green < 180 or blue < 180:
                count += 1
    return count


def main():
    with tempfile.TemporaryDirectory(prefix="dui-android-viewport-") as tmp:
        tmp_path = Path(tmp)
        model_path = tmp_path / "viewport-model.json"
        tree_path = tmp_path / "viewport-tree.json"
        png_path = tmp_path / "viewport.png"
        frames_path = tmp_path / "viewport.frames.json"
        diagnostics_path = tmp_path / "viewport.diagnostics.json"
        model = {
            "schemaVersion": 1,
            "files": [{"path": "viewport-fixture"}],
            "components": [{
                "id": "component",
                "name": "ViewportProbe",
                "root": {"kind": "element", "id": "root", "tag": "main", "children": []},
            }],
            "tokens": [],
            "motion": [],
        }
        nested_child = box("nested-child", 10, 700, 300, 700, "NESTED OVERFLOW")
        nested_parent = box("nested-parent", 0, 700, 390, 300, children=[nested_child])
        tree = {
            "component": "component",
            "viewport": {"width": 390, "height": 844},
            "root": box("root", 0, 0, 390, 3000, children=[
                box("top", 10, 0, 300, 60, "TOP MARKER"),
                box("middle", 10, 500, 300, 60, "MIDDLE MARKER"),
                box("below-viewport", 10, 1500, 300, 60, "BELOW VIEWPORT"),
                nested_parent,
            ]),
        }
        write_json(model_path, model)
        write_json(tree_path, tree)
        capture_expanded.render_jobs([{
            "name": "shared-viewport-origin",
            "model": str(model_path),
            "component": "component",
            "layoutTree": str(tree_path),
            "png": str(png_path),
            "frames": str(frames_path),
            "diagnostics": str(diagnostics_path),
            "unresolvedLabels": False,
        }])
        width, height, rows = parse_png(png_path.read_bytes())
        channels = len(rows[0]) // width
        if (width, height) != (390, 844):
            raise AssertionError(f"unexpected capture size {width}x{height}")
        top = dark_pixels(rows, channels, width, height, 10, 0, 250, 42)
        middle = dark_pixels(rows, channels, width, height, 10, 500, 270, 545)
        nested = dark_pixels(rows, channels, width, height, 10, 700, 290, 745)
        centered = dark_pixels(rows, channels, width, height, 10, 400, 290, 470)
        if top < 20:
            raise AssertionError(f"long document does not start with the y=0 marker (dark pixels {top})")
        if middle < 20:
            raise AssertionError(f"the y=500 marker is not at its shared-layout coordinate (dark pixels {middle})")
        if nested < 20:
            raise AssertionError(f"the overflowing nested child was recentered away from y=700 (dark pixels {nested})")
        if centered != 0:
            raise AssertionError(f"the below-viewport marker is still centered into the capture (dark pixels {centered})")
    print("Android shared-layout viewport origin checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
