"""Lightweight local unit tests for the RTL gtk-flow-inline fixture reusing ../gtk-flow-inline/capture.py."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unicodedata
import unittest

HERE = Path(__file__).resolve().parent
SHARED = HERE.parent / "gtk-flow-inline"
sys.path.insert(0, str(SHARED))

import capture
import capture_test


class FakeRect:
    def __init__(self, x, y, width, height):
        self.x = x
        self.y = y
        self.width = width
        self.height = height


class FakeRtlTextView(capture_test.FakeTextView):
    def __init__(self, rects_by_offset, offset_dx=0, offset_dy=0):
        super().__init__()
        self._rects = rects_by_offset
        self._dx = offset_dx
        self._dy = offset_dy

    def get_iter_location(self, it):
        x, y, w, h = self._rects[it.get_offset()]
        return FakeRect(x, y, w, h)

    def buffer_to_window_coords(self, _window_type, bx, by):
        return bx + self._dx, by + self._dy


class RtlCaptureUnitTests(unittest.TestCase):
    def test_rtl_authored_has_genuine_strong_hebrew_and_arabic_and_matches_shared_source_ui(self):
        authored = capture.load_authored(HERE / "authored.json")
        self.assertEqual(authored["direction"], "rtl")
        objects = capture.parse_source_ui(SHARED / "source.ui")
        self.assertIn("inline-view", objects)
        self.assertIn(authored["widget"]["id"], objects)

        text_runs = [entry["text"] for entry in authored["insertions"] if entry["type"] == "text"]
        self.assertEqual(len(text_runs), 2)
        all_chars = "".join(text_runs)
        bidi_classes = {unicodedata.bidirectional(ch) for ch in all_chars}
        self.assertIn("R", bidi_classes, "expected strong Hebrew (R) characters")
        self.assertIn("AL", bidi_classes, "expected strong Arabic (AL) characters")
        self.assertNotIn("L", bidi_classes, "RTL fixture must not contain strong LTR characters")

    def test_rtl_extract_lower_realize_round_trip(self):
        authored = capture.load_authored(HERE / "authored.json")
        source_view = capture_test.FakeTextView()
        capture.populate_authored_text_view(
            source_view,
            authored,
            lambda name: capture_test.FakeWidget(name) if name == "chip" else None,
            "LTR",
            "RTL",
        )
        extracted = capture.extract_from_text_view(
            source_view,
            "LTR",
            "RTL",
            none_value="NONE",
            default_direction="LTR",
        )
        self.assertEqual(extracted["operation"], "Gtk.TextView.anchor")
        self.assertEqual(extracted["values"]["direction"], "rtl")
        self.assertEqual(extracted["anchors"][0]["offset"], 5)
        self.assertEqual(extracted["bufferText"], "שלום \ufffc العربية ")

        with tempfile.TemporaryDirectory(prefix="gtk-flow-inline-rtl-py-") as tmp:
            root = Path(tmp)
            for width in (390, 1440):
                for scale in (1, 2):
                    case = root / f"{width}-{scale}"
                    case.mkdir()
                    (case / "read.json").write_text(
                        json.dumps(
                            {"operation": extracted["operation"], "values": extracted["values"]},
                            ensure_ascii=False,
                        )
                        + "\n",
                        encoding="utf-8",
                    )

            proc = subprocess.run(
                ["node", str(SHARED / "lower.mjs"), str(root)],
                check=True,
                capture_output=True,
                text=True,
            )
            summary = json.loads(proc.stdout)
            self.assertEqual(len(summary["cases"]), 4)
            lowered = json.loads((root / "390-1" / "lowered.json").read_text(encoding="utf-8"))
            self.assertEqual(lowered["hashes"]["target"], lowered["hashes"]["repeat"])
            self.assertNotEqual(lowered["hashes"]["moved"], lowered["hashes"]["repeat"])

            realized = {}
            for mode in ("target", "repeat", "moved"):
                view = capture_test.FakeTextView()
                anchors = capture.realize_into_text_view(
                    view,
                    lowered[mode],
                    lambda name: capture_test.FakeWidget(name) if name == "chip" else None,
                    "LTR",
                    "RTL",
                )
                re_extracted = capture.extract_from_text_view(view, "LTR", "RTL")
                realized[mode] = {
                    "bufferText": re_extracted["bufferText"],
                    "offset": anchors[0]["offset"],
                    "direction": re_extracted["values"]["direction"],
                    "runs": re_extracted["values"]["runs"],
                }

            self.assertEqual(realized["target"], realized["repeat"])
            self.assertEqual(realized["target"]["offset"], 5)
            self.assertEqual(realized["moved"]["offset"], 14)
            self.assertEqual(realized["moved"]["direction"], "rtl")
            self.assertEqual(realized["moved"]["bufferText"], "שלום  العربية \ufffc")

    def test_measure_and_summarize_visual_runs_handles_pango_rtl_negative_widths(self):
        authored = capture.load_authored(HERE / "authored.json")
        # Offsets 0..4: "שלום " (rightmost), offset 5: chip (middle), offsets 6..14: " العربية " (leftmost).
        # Use negative widths matching Pango RTL index_to_pos conventions.
        rects = {
            0: (386, 0, -10, 19),
            1: (376, 0, -9, 19),
            2: (367, 0, -5, 19),
            3: (362, 0, -10, 19),
            4: (352, 0, -5, 19),
            5: (347, 3, -24, 12),
            6: (323, 0, -5, 19),
            7: (318, 0, -6, 19),
            8: (312, 0, -6, 19),
            9: (306, 0, -9, 19),
            10: (297, 0, -7, 19),
            11: (290, 0, -8, 19),
            12: (282, 0, -8, 19),
            13: (274, 0, -8, 19),
            14: (266, 0, -5, 19),
        }
        view = FakeRtlTextView(rects)
        capture.populate_authored_text_view(
            view,
            authored,
            lambda name: capture_test.FakeWidget(name) if name == "chip" else None,
            "LTR",
            "RTL",
        )
        extracted = capture.extract_from_text_view(view, "LTR", "RTL")
        char_locs = capture.measure_char_locations(view, widget_window_type="WIDGET")
        self.assertEqual(len(char_locs), 15)
        self.assertEqual(char_locs[5]["visualRect"], [323, 3, 24, 12])

        run_bounds, visual_order = capture.summarize_visual_runs(
            extracted["values"]["runs"],
            char_locs,
            {"chip": [323.0, 3.0, 24.0, 12.0]},
        )
        self.assertEqual([entry["runIndex"] for entry in visual_order], [2, 1, 0])
        self.assertEqual([entry["kind"] for entry in visual_order], ["text", "anchor", "text"])
        self.assertEqual(run_bounds[0]["intraRunOrder"], "rtl")
        self.assertEqual(run_bounds[2]["intraRunOrder"], "rtl")
        self.assertEqual(run_bounds[0]["strongBidiClasses"], ["R"])
        self.assertEqual(run_bounds[2]["strongBidiClasses"], ["AL"])


if __name__ == "__main__":
    unittest.main()
