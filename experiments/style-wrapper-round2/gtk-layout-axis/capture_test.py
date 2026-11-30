import json
from pathlib import Path
import subprocess
import tempfile
import unittest

import capture

HERE = Path(__file__).resolve().parent


class FakeChild:
    def __init__(self, name):
        self._name = name
        self._next = None

    def get_name(self):
        return self._name

    def get_next_sibling(self):
        return self._next


class FakeBox:
    def __init__(self, orientation="H", spacing=0, homogeneous=False):
        self._orientation = orientation
        self._spacing = spacing
        self._homogeneous = homogeneous
        self._children = []

    def get_orientation(self):
        return self._orientation

    def set_orientation(self, value):
        self._orientation = value

    def get_spacing(self):
        return self._spacing

    def set_spacing(self, value):
        self._spacing = value

    def get_homogeneous(self):
        return self._homogeneous

    def set_homogeneous(self, value):
        self._homogeneous = bool(value)

    def append(self, child):
        if self._children:
            self._children[-1]._next = child
        child._next = None
        self._children.append(child)

    def get_first_child(self):
        return self._children[0] if self._children else None


class CapturePureTests(unittest.TestCase):
    def test_source_ui_matches_authored_and_isolates_homogeneous(self):
        authored = capture.load_authored()
        boxes = capture.parse_source_ui()
        self.assertIn(authored["boxId"], boxes)
        self.assertIn(authored["homogeneousBoxId"], boxes)

        primary = boxes[authored["boxId"]]
        homogeneous = boxes[authored["homogeneousBoxId"]]
        self.assertEqual(primary["class"], "GtkBox")
        self.assertEqual(homogeneous["class"], "GtkBox")
        self.assertEqual(primary["properties"]["orientation"], authored["axis"])
        self.assertEqual(homogeneous["properties"]["orientation"], authored["axis"])
        self.assertEqual(int(primary["properties"]["spacing"]), authored["spacing"])
        self.assertEqual(int(homogeneous["properties"]["spacing"]), authored["spacing"])
        self.assertEqual(primary["properties"]["homogeneous"], "false")
        self.assertEqual(homogeneous["properties"]["homogeneous"], "true")

        for box in (primary, homogeneous):
            self.assertEqual(len(box["children"]), len(authored["children"]))
            for child_xml, spec in zip(box["children"], authored["children"]):
                self.assertEqual(child_xml["class"], "GtkDrawingArea")
                self.assertEqual(child_xml["properties"]["name"], spec["id"])
                self.assertEqual(int(child_xml["properties"]["width-request"]), spec["width"])
                self.assertEqual(int(child_xml["properties"]["height-request"]), spec["height"])
                self.assertEqual(child_xml["properties"]["halign"], "start")
                self.assertEqual(child_xml["properties"]["valign"], "start")

    def test_extract_lower_cli_realize_round_trip(self):
        authored = capture.load_authored()
        primary_box = FakeBox(orientation="H", spacing=authored["spacing"], homogeneous=False)
        hom_box = FakeBox(orientation="H", spacing=authored["spacing"], homogeneous=True)
        for child in authored["children"]:
            primary_box.append(FakeChild(child["id"]))
            hom_box.append(FakeChild(child["id"]))

        src_read = capture.extract_from_box(primary_box, "H", "V")
        hom_read = capture.extract_from_box(hom_box, "H", "V")
        self.assertEqual(src_read["operation"], "Gtk.Box.orientation")
        self.assertEqual(src_read["values"], {
            "axis": "horizontal",
            "children": ["first", "second", "third"],
            "spacing": 10,
        })
        self.assertEqual(hom_read["values"], {
            "axis": "horizontal",
            "children": ["first", "second", "third"],
            "spacing": 10,
            "homogeneous": True,
        })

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
                    (case / "read-homogeneous.json").write_text(
                        json.dumps({"operation": hom_read["operation"], "values": hom_read["values"]}),
                        encoding="utf-8",
                    )

            subprocess.run(["node", str(HERE / "lower.mjs"), str(root)], check=True, capture_output=True)
            lowered = json.loads((root / "390-1" / "lowered.json").read_text(encoding="utf-8"))

            expectations = [
                ("target", "H", 10, False),
                ("repeat", "H", 10, False),
                ("flipped", "V", 10, False),
                ("homogeneousDropped", "H", 10, False),
                ("homogeneousReplayed", "H", 10, True),
            ]
            for plan_key, exp_orient, exp_spacing, exp_hom in expectations:
                box = FakeBox()
                capture.realize_into_box(box, lowered[plan_key], FakeChild, "H", "V")
                re_read = capture.extract_from_box(box, "H", "V")
                self.assertEqual(box.get_orientation(), exp_orient)
                self.assertEqual(box.get_spacing(), exp_spacing)
                self.assertEqual(box.get_homogeneous(), exp_hom)
                self.assertEqual(re_read["liveBox"]["children"], ["first", "second", "third"])


if __name__ == "__main__":
    unittest.main()
