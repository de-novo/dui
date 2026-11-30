import json
from pathlib import Path
import subprocess
import tempfile
import unittest

import capture

HERE = Path(__file__).resolve().parent
ALIGN_MAP = {"fill": "FILL", "start": "START", "center": "CENTER", "end": "END"}
OVERFLOW_MAP = {"visible": "VISIBLE", "hidden": "HIDDEN"}


class FakeWidget:
    def __init__(self, name, halign="FILL", valign="FILL", margins=None):
        self._name = name
        self._halign = halign
        self._valign = valign
        margins = margins or {}
        self._margin_start = int(margins.get("start", 0))
        self._margin_top = int(margins.get("top", 0))
        self._margin_end = int(margins.get("end", 0))
        self._margin_bottom = int(margins.get("bottom", 0))
        self._next = None

    def get_name(self):
        return self._name

    def get_halign(self):
        return self._halign

    def set_halign(self, value):
        self._halign = value

    def get_valign(self):
        return self._valign

    def set_valign(self, value):
        self._valign = value

    def get_margin_start(self):
        return self._margin_start

    def set_margin_start(self, value):
        self._margin_start = int(value)

    def get_margin_top(self):
        return self._margin_top

    def set_margin_top(self, value):
        self._margin_top = int(value)

    def get_margin_end(self):
        return self._margin_end

    def set_margin_end(self, value):
        self._margin_end = int(value)

    def get_margin_bottom(self):
        return self._margin_bottom

    def set_margin_bottom(self, value):
        self._margin_bottom = int(value)

    def get_next_sibling(self):
        return self._next


class FakeOverlay:
    def __init__(self, overflow="VISIBLE"):
        self._overflow = overflow
        self._main = None
        self._overlays = []
        self._measure = {}
        self._clip = {}

    def _relink(self):
        ordered = []
        if self._main is not None:
            ordered.append(self._main)
        ordered.extend(self._overlays)
        for index, widget in enumerate(ordered):
            widget._next = ordered[index + 1] if index + 1 < len(ordered) else None

    def get_overflow(self):
        return self._overflow

    def set_overflow(self, value):
        self._overflow = value

    def set_child(self, child):
        self._main = child
        self._relink()

    def get_child(self):
        return self._main

    def add_overlay(self, child):
        self._overlays.append(child)
        self._measure.setdefault(child, False)
        self._clip.setdefault(child, False)
        self._relink()

    def get_first_child(self):
        if self._main is not None:
            return self._main
        return self._overlays[0] if self._overlays else None

    def get_measure_overlay(self, child):
        return bool(self._measure.get(child, False))

    def set_measure_overlay(self, child, value):
        self._measure[child] = bool(value)

    def get_clip_overlay(self, child):
        return bool(self._clip.get(child, False))

    def set_clip_overlay(self, child, value):
        self._clip[child] = bool(value)


def build_fake_overlay(cfg, measure_list):
    overlay = FakeOverlay()
    for index, child_id in enumerate(cfg["children"]):
        h, v = capture.token_to_align_pair(cfg["alignment"][child_id], ALIGN_MAP)
        widget = FakeWidget(child_id, halign=h, valign=v, margins=cfg["offsets"][child_id])
        if index == 0:
            overlay.set_child(widget)
        else:
            overlay.add_overlay(widget)
            overlay.set_measure_overlay(widget, child_id in measure_list)
            overlay.set_clip_overlay(widget, False)
    return overlay


class CapturePureTests(unittest.TestCase):
    def test_source_ui_matches_authored_and_isolates_measure_overlay(self):
        authored = capture.load_authored()
        overlays = capture.parse_source_ui()
        specs = {child["id"]: child for child in authored["children"]}

        for key in ("primaryOverlayId", "measureFalseOverlayId", "measureTrueOverlayId"):
            self.assertIn(authored[key], overlays)
            obj = overlays[authored[key]]
            self.assertEqual(obj["class"], "GtkOverlay")
            self.assertEqual(obj["properties"]["overflow"], "visible")

        primary_xml = overlays[authored["primaryOverlayId"]]
        self.assertEqual([c["properties"]["name"] for c in primary_xml["children"]], authored["primary"]["children"])
        self.assertEqual([c["role"] for c in primary_xml["children"]], ["main", "overlay", "overlay"])
        for child_xml in primary_xml["children"]:
            cid = child_xml["properties"]["name"]
            spec = specs[cid]
            self.assertEqual(child_xml["class"], "GtkDrawingArea")
            self.assertEqual(int(child_xml["properties"]["width-request"]), spec["width"])
            self.assertEqual(int(child_xml["properties"]["height-request"]), spec["height"])
            off = authored["primary"]["offsets"][cid]
            for edge in ("start", "top", "end", "bottom"):
                self.assertEqual(int(child_xml["properties"][f"margin-{edge}"]), off[edge])
            if child_xml["role"] == "overlay":
                self.assertEqual(child_xml["layout"]["measure"], "false")
                self.assertEqual(child_xml["layout"]["clip-overlay"], "false")

        mf_xml = overlays[authored["measureFalseOverlayId"]]
        mt_xml = overlays[authored["measureTrueOverlayId"]]
        self.assertEqual([c["properties"]["name"] for c in mf_xml["children"]], authored["measureControl"]["children"])
        self.assertEqual([c["properties"]["name"] for c in mt_xml["children"]], authored["measureControl"]["children"])
        for mf_child, mt_child in zip(mf_xml["children"], mt_xml["children"]):
            self.assertEqual(mf_child["properties"], mt_child["properties"])
            self.assertEqual(mf_child["role"], mt_child["role"])
            if mf_child["properties"]["name"] == "wide":
                self.assertEqual(mf_child["layout"]["measure"], "false")
                self.assertEqual(mt_child["layout"]["measure"], "true")
            elif mf_child["role"] == "overlay":
                self.assertEqual(mf_child["layout"]["measure"], "false")
                self.assertEqual(mt_child["layout"]["measure"], "false")

    def test_extract_lower_cli_realize_round_trip(self):
        authored = capture.load_authored()
        primary_ov = build_fake_overlay(authored["primary"], authored["primary"]["measureOverlay"])
        mf_ov = build_fake_overlay(authored["measureControl"], authored["measureControl"]["measureFalse"])
        mt_ov = build_fake_overlay(authored["measureControl"], authored["measureControl"]["measureTrue"])

        src_read = capture.extract_from_overlay(primary_ov, ALIGN_MAP, OVERFLOW_MAP)
        mf_read = capture.extract_from_overlay(mf_ov, ALIGN_MAP, OVERFLOW_MAP)
        mt_read = capture.extract_from_overlay(mt_ov, ALIGN_MAP, OVERFLOW_MAP)

        self.assertEqual(src_read["operation"], "Gtk.Overlay")
        self.assertNotIn("measureOverlay", src_read["values"])
        self.assertNotIn("measureOverlay", mf_read["values"])
        self.assertEqual(mt_read["values"]["measureOverlay"], ["wide"])

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for width, _height in capture.VIEWPORTS:
                for scale in (1, 2):
                    case = root / f"{width}-{scale}"
                    case.mkdir(parents=True)
                    (case / "read.json").write_text(
                        json.dumps({"operation": src_read["operation"], "values": src_read["values"]}),
                        encoding="utf-8",
                    )
                    (case / "read-measure-false.json").write_text(
                        json.dumps({"operation": mf_read["operation"], "values": mf_read["values"]}),
                        encoding="utf-8",
                    )
                    (case / "read-measure-true.json").write_text(
                        json.dumps({"operation": mt_read["operation"], "values": mt_read["values"]}),
                        encoding="utf-8",
                    )

            subprocess.run(["node", str(HERE / "lower.mjs"), str(root)], check=True, capture_output=True)
            lowered = json.loads((root / "390-1" / "lowered.json").read_text(encoding="utf-8"))

            expectations = [
                ("target", ["base", "mid", "front"], "bottomEnd", {"start": 0, "top": 0, "end": 22, "bottom": 16}, []),
                ("repeat", ["base", "mid", "front"], "bottomEnd", {"start": 0, "top": 0, "end": 22, "bottom": 16}, []),
                ("reordered", ["base", "front", "mid"], "bottomEnd", {"start": 0, "top": 0, "end": 22, "bottom": 16}, []),
                ("shifted", ["base", "mid", "front"], "topEnd", {"start": 0, "top": 8, "end": 6, "bottom": 0}, []),
                ("measureTrueDropped", ["base", "wide", "anchor"], None, None, []),
                ("measureTrueReplayed", ["base", "wide", "anchor"], None, None, ["wide"]),
            ]
            for plan_key, exp_children, exp_front_align, exp_front_off, exp_measure in expectations:
                ov = FakeOverlay()
                capture.realize_into_overlay(ov, lowered[plan_key], FakeWidget, ALIGN_MAP, OVERFLOW_MAP)
                re_read = capture.extract_from_overlay(ov, ALIGN_MAP, OVERFLOW_MAP)
                self.assertEqual(re_read["liveOverlay"]["children"], exp_children)
                self.assertEqual(re_read["liveOverlay"]["measureOverlay"], exp_measure)
                self.assertEqual(re_read["liveOverlay"]["childClip"], "visible")
                if exp_front_align is not None:
                    self.assertEqual(re_read["liveOverlay"]["alignment"]["front"], exp_front_align)
                    self.assertEqual(re_read["liveOverlay"]["offsets"]["front"], exp_front_off)

    def test_realize_rejects_untested_bounds_child_clip(self):
        authored = capture.load_authored()
        ov = FakeOverlay()
        bad_plan = {
            "operation": "overlay-child",
            "fields": {
                "children": authored["primary"]["children"],
                "alignment": authored["primary"]["alignment"],
                "offsets": authored["primary"]["offsets"],
                "childClip": "bounds",
            },
            "platformFields": {},
        }
        with self.assertRaises(ValueError):
            capture.realize_into_overlay(ov, bad_plan, FakeWidget, ALIGN_MAP, OVERFLOW_MAP)


if __name__ == "__main__":
    unittest.main()
