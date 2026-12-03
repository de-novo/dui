#!/usr/bin/env python3
"""Glyph-coverage proof for the Android shared-layout text path.

The first family is intentionally missing. Hangul, CJK and emoji must still measure
and paint through Android font fallback with zero missing glyphs, and the capture must
contain non-background glyph pixels. This is explicit emulator verification tooling.
"""
import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import importlib.util

_CAPTURE_SPEC = importlib.util.spec_from_file_location("capture_expanded", Path(__file__).with_name("capture-expanded.py"))
capture_expanded = importlib.util.module_from_spec(_CAPTURE_SPEC)
_CAPTURE_SPEC.loader.exec_module(capture_expanded)
from check import parse_png, pixel

TEXT = "한국어 中文 😀"
FAMILY = "Dui Missing Family 31e6f42d, system-ui, sans-serif"


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, separators=(",", ":")))


def main():
    with tempfile.TemporaryDirectory(prefix="dui-android-glyphs-") as tmp:
        tmp_path = Path(tmp)
        model_path = tmp_path / "glyph-model.json"
        tree_path = tmp_path / "glyph-tree.json"
        png_path = tmp_path / "glyph.png"
        frames_path = tmp_path / "glyph.frames.json"
        diagnostics_path = tmp_path / "glyph.diagnostics.json"
        text_expr = {"kind": "literal", "value": {"kind": "string", "value": TEXT}}
        model = {
            "schemaVersion": 1,
            "files": [{"path": "glyph-fixture"}],
            "components": [{
                "id": "component",
                "name": "GlyphProbe",
                "root": {
                    "kind": "element",
                    "id": "root",
                    "tag": "div",
                    "children": [{"kind": "text", "id": "probe-text", "parts": [text_expr]}],
                },
            }],
            "tokens": [],
            "motion": [],
        }
        tree = {
            "component": "component",
            "viewport": {"width": 390, "height": 844},
            "root": {
                "id": "root",
                "kind": "element",
                "tag": "div",
                "x": 0,
                "y": 0,
                "width": 390,
                "height": 120,
                "textLines": [{
                    "line": 0,
                    "text": TEXT,
                    "nodeId": "probe-text",
                    "x": 12,
                    "y": 12,
                    "width": 220,
                    "height": 29,
                    "baseline": 36,
                    "style": {
                        "font": {"family": FAMILY, "size": 24, "weight": 400, "italic": False, "letterSpacing": 0},
                        "whiteSpace": "nowrap",
                    },
                }],
                "children": [],
            },
        }
        write_json(model_path, model)
        write_json(tree_path, tree)
        capture_expanded.render_jobs([{
            "name": "glyph-coverage",
            "model": str(model_path),
            "component": "component",
            "layoutTree": str(tree_path),
            "png": str(png_path),
            "frames": str(frames_path),
            "diagnostics": str(diagnostics_path),
            "glyphCoverageProbe": True,
            "unresolvedLabels": False,
        }])
        diagnostics = json.loads(diagnostics_path.read_text())
        if diagnostics.get("measuredMissingGlyphs") != 0:
            raise AssertionError(f"measuring missing glyphs: {diagnostics.get('measuredMissingGlyphs')}")
        if diagnostics.get("paintedMissingGlyphs") != 0:
            raise AssertionError(f"painting missing glyphs: {diagnostics.get('paintedMissingGlyphs')}")
        measured_width = diagnostics.get("measuredProbeWidth", 0)
        measured_height = diagnostics.get("measuredProbeHeight", 0)
        measured_ascent = diagnostics.get("measuredProbeAscent", 0)
        if measured_width <= 0 or measured_height <= 0 or measured_ascent <= 0:
            raise AssertionError(f"nonpositive glyph metrics: width={measured_width} height={measured_height} ascent={measured_ascent}")
        print(f"Android measured probe width={measured_width} height={measured_height} ascent={measured_ascent}")
        width, height, rows = parse_png(png_path.read_bytes())
        channels = len(rows[0]) // width
        if (width, height) != (390, 844):
            raise AssertionError(f"unexpected capture size {width}x{height}")
        dark = 0
        for yy in range(12, 56):
            for xx in range(12, 250):
                red, green, blue = pixel(rows, channels, xx, yy)[:3]
                if red < 180 or green < 180 or blue < 180:
                    dark += 1
        if dark < 100:
            raise AssertionError(f"glyph capture has only {dark} non-background pixels")
    print("Android text-stack glyph coverage checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
