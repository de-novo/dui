#!/usr/bin/env python3
"""Unit and fixture tests for Android/Compose secondary alignment support (#619)."""

from __future__ import annotations

import json
import struct
import sys
import unittest
import zlib
from pathlib import Path

TOOLS_DIR = Path(__file__).resolve().parent
ROOT = TOOLS_DIR.parents[2]
sys.path.insert(0, str(TOOLS_DIR))

import check as android_check  # noqa: E402
import generate_column  # noqa: E402
import generate_fixtures  # noqa: E402


def encode_rgba_png(width: int, height: int, pixels: bytearray) -> bytes:
    """Encode an RGBA pixel buffer as an uncompressed filter-0 PNG."""
    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        raw.extend(pixels[y * stride : (y + 1) * stride])

    def chunk(kind: bytes, payload: bytes) -> bytes:
        crc = zlib.crc32(kind + payload) & 0xFFFFFFFF
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), level=1))
        + chunk(b"IEND", b"")
    )


def parse_hex(color: str) -> tuple[int, int, int, int]:
    return int(color[1:3], 16), int(color[3:5], 16), int(color[5:7], 16), 255


def fill_rect(buf: bytearray, width: int, height: int, x: int, y: int, w: int, h: int, color: str) -> None:
    rgba = bytes(parse_hex(color))
    x0, y0 = max(0, x), max(0, y)
    x1, y1 = min(width, x + w), min(height, y + h)
    for row in range(y0, y1):
        base = (row * width + x0) * 4
        buf[base : base + (x1 - x0) * 4] = rgba * (x1 - x0)


def render_scene_png(
    container_w: int,
    container_h: int,
    rects: list[tuple[int, int, int, int, str]],
    viewport_w: int = 390,
    viewport_h: int = 844,
) -> bytes:
    buf = bytearray(bytes(parse_hex("#ffffff")) * (viewport_w * viewport_h))
    fill_rect(buf, viewport_w, viewport_h, 0, 0, container_w, container_h, "#e0e0e0")
    for x, y, w, h, color in rects:
        fill_rect(buf, viewport_w, viewport_h, x, y, w, h, color)
    return encode_rgba_png(viewport_w, viewport_h, buf)


class SecondaryAlignmentFixtureTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.model = json.loads((ROOT / "adapters/render-android/fixtures/cells.json").read_text())
        cls.by_name = {c["name"]: c for c in cls.model["components"]}
        cls.column = json.loads((ROOT / "rules/render/android.json").read_text())
        cls.column_by_cell = {c["cell"]: c for c in cls.column["cells"]}

    def test_fixtures_isolate_all_four_secondary_alignment_properties(self) -> None:
        for prop in ("justifyItems", "justifySelf", "alignSelf", "alignContent"):
            matching = [name for name in self.by_name if name.startswith(f"style.{prop}=")]
            self.assertGreater(len(matching), 0, f"missing fixture cells for {prop}")
            for cell in matching:
                target = self.by_name[cell]["root"]["children"][0]
                target_styles = {d["property"]: d["value"] for d in target.get("style", [])}
                children = target.get("children", [])
                if prop in ("justifyItems", "justifySelf"):
                    self.assertEqual(target_styles.get("display"), {"kind": "keyword", "value": "grid"}, cell)
                    self.assertEqual(len(children), 1, cell)
                elif prop == "alignSelf":
                    self.assertEqual(target_styles.get("display"), {"kind": "keyword", "value": "flex"}, cell)
                    self.assertEqual(len(children), 1, cell)
                else:
                    self.assertEqual(target_styles.get("display"), {"kind": "keyword", "value": "flex"}, cell)
                    self.assertEqual(target_styles.get("wrap"), {"kind": "keyword", "value": "wrap"}, cell)
                    self.assertEqual(len(children), 2, cell)

                if prop in ("justifySelf", "alignSelf"):
                    child_props = {d["property"] for d in children[0].get("style", [])}
                    self.assertIn(prop, child_props, f"{cell} must place {prop} on child")
                    self.assertNotIn(prop, target_styles, f"{cell} must not place {prop} on container")
                else:
                    self.assertIn(prop, target_styles, f"{cell} must place {prop} on container")

    def test_positive_semantic_probes_pass_for_expected_geometry(self) -> None:
        blue = "#2050a0"
        green = "#3c8c3c"
        capture = {"width": 390, "height": 844, "fontScale": 1.0}

        cases: list[tuple[str, int, int, list[tuple[int, int, int, int, str]]]] = [
            # justifyItems
            ("style.justifyItems=start", 160, 80, [(0, 0, 32, 24, blue)]),
            ("style.justifyItems=token", 160, 80, [(0, 0, 32, 24, blue)]),
            ("style.justifyItems=center", 160, 80, [(64, 0, 32, 24, blue)]),
            ("style.justifyItems=end", 160, 80, [(128, 0, 32, 24, blue)]),
            ("style.justifyItems=stretch", 160, 80, [(0, 0, 160, 24, blue)]),
            # justifySelf
            ("style.justifySelf=auto", 160, 80, [(128, 0, 32, 24, blue)]),
            ("style.justifySelf=token", 160, 80, [(128, 0, 32, 24, blue)]),
            ("style.justifySelf=start", 160, 80, [(0, 0, 32, 24, blue)]),
            ("style.justifySelf=center", 160, 80, [(64, 0, 32, 24, blue)]),
            ("style.justifySelf=end", 160, 80, [(128, 0, 32, 24, blue)]),
            ("style.justifySelf=stretch", 160, 80, [(0, 0, 160, 24, blue)]),
            # alignSelf
            ("style.alignSelf=auto", 160, 80, [(0, 56, 32, 24, blue)]),
            ("style.alignSelf=token", 160, 80, [(0, 56, 32, 24, blue)]),
            ("style.alignSelf=start", 160, 80, [(0, 0, 32, 24, blue)]),
            ("style.alignSelf=center", 160, 80, [(0, 28, 32, 24, blue)]),
            ("style.alignSelf=end", 160, 80, [(0, 56, 32, 24, blue)]),
            ("style.alignSelf=stretch", 160, 80, [(0, 0, 32, 80, blue)]),
            # alignContent
            ("style.alignContent=start", 160, 120, [(0, 0, 100, 24, blue), (0, 24, 100, 24, green)]),
            ("style.alignContent=token", 160, 120, [(0, 0, 100, 24, blue), (0, 24, 100, 24, green)]),
            ("style.alignContent=center", 160, 120, [(0, 36, 100, 24, blue), (0, 60, 100, 24, green)]),
            ("style.alignContent=end", 160, 120, [(0, 72, 100, 24, blue), (0, 96, 100, 24, green)]),
            ("style.alignContent=stretch", 160, 120, [(0, 0, 100, 60, blue), (0, 60, 100, 60, green)]),
            ("style.alignContent=spaceBetween", 160, 120, [(0, 0, 100, 24, blue), (0, 96, 100, 24, green)]),
            ("style.alignContent=spaceAround", 160, 120, [(0, 18, 100, 24, blue), (0, 78, 100, 24, green)]),
            ("style.alignContent=spaceEvenly", 160, 120, [(0, 24, 100, 24, blue), (0, 72, 100, 24, green)]),
        ]

        for cell, cw, ch, rects in cases:
            self.assertTrue(android_check.has_semantic_probe(cell), f"missing probe flag for {cell}")
            png = render_scene_png(cw, ch, rects)
            outcome, detail = android_check.semantic_assertion({"cell": cell}, capture, png)
            self.assertEqual(outcome, "supported", f"{cell} failed: {detail}")

    def test_negative_probes_reject_wrong_geometry(self) -> None:
        blue = "#2050a0"
        green = "#3c8c3c"
        capture = {"width": 390, "height": 844, "fontScale": 1.0}
        # Child stuck at top-left (0,0) must fail center/end/stretch probes.
        stuck_single = render_scene_png(160, 80, [(0, 0, 32, 24, blue)])
        for cell in (
            "style.justifyItems=center",
            "style.justifyItems=end",
            "style.justifyItems=stretch",
            "style.justifySelf=auto",
            "style.justifySelf=center",
            "style.justifySelf=end",
            "style.justifySelf=stretch",
            "style.alignSelf=auto",
            "style.alignSelf=center",
            "style.alignSelf=end",
            "style.alignSelf=stretch",
        ):
            outcome, _ = android_check.semantic_assertion({"cell": cell}, capture, stuck_single)
            self.assertEqual(outcome, "assertion-failed", f"{cell} should reject wrong geometry")

        # Two lines packed at start (y=0, y=24) must fail non-start alignContent probes.
        packed_start = render_scene_png(160, 120, [(0, 0, 100, 24, blue), (0, 24, 100, 24, green)])
        for cell in (
            "style.alignContent=center",
            "style.alignContent=end",
            "style.alignContent=stretch",
            "style.alignContent=spaceBetween",
            "style.alignContent=spaceAround",
            "style.alignContent=spaceEvenly",
        ):
            outcome, _ = android_check.semantic_assertion({"cell": cell}, capture, packed_start)
            self.assertEqual(outcome, "assertion-failed", f"{cell} should reject start-packed lines")

    def test_baseline_and_unresolved_stay_honestly_unsupported(self) -> None:
        capture = {"width": 390, "height": 844, "fontScale": 1.0}
        blank = render_scene_png(160, 80, [])
        for prop in ("justifyItems", "justifySelf", "alignSelf", "alignContent"):
            baseline_cell = f"style.{prop}=baseline"
            outcome, detail = android_check.semantic_assertion({"cell": baseline_cell}, capture, blank)
            self.assertEqual(outcome, "platform-lacks", f"{baseline_cell}: {detail}")
            self.assertIn("baseline", detail)

            for unproved in ("unresolved", "inherit"):
                cell = f"style.{prop}={unproved}"
                outcome, _ = android_check.semantic_assertion({"cell": cell}, capture, blank)
                self.assertEqual(outcome, "not-implemented", f"{cell} must not claim supported")

    def test_android_rule_column_honesty_and_mappings(self) -> None:
        errors = android_check.validate_column_shape(self.column)
        self.assertEqual(errors, [], f"android.json shape errors: {errors}")

        for prop in ("justifyItems", "justifySelf", "alignSelf", "alignContent"):
            baseline = self.column_by_cell[f"style.{prop}=baseline"]
            self.assertEqual(baseline["status"], "unsupported")
            self.assertEqual(baseline["reason"], "platform-lacks")

            unresolved = self.column_by_cell[f"style.{prop}=unresolved"]
            self.assertEqual(unresolved["status"], "unsupported")

            mapping = generate_column.mapping_for(f"style.{prop}=center")
            self.assertIn("shared dui-layout", mapping)

        # When proof has not been captured on this machine, never falsely claim supported.
        if self.column["renderer"]["environment"] == "proof not captured on this machine":
            for prop in ("justifyItems", "justifySelf", "alignSelf", "alignContent"):
                for cell, row in self.column_by_cell.items():
                    if cell.startswith(f"style.{prop}="):
                        self.assertEqual(
                            row["status"],
                            "unsupported",
                            f"{cell} must not be marked supported without emulator proof",
                        )


if __name__ == "__main__":
    unittest.main()
