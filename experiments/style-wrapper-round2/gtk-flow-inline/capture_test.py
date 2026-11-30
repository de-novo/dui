"""Lightweight local unit tests for capture.py without requiring GTK or Xvfb."""

import json
from pathlib import Path
import subprocess
import tempfile
import unittest

import capture

HERE = Path(__file__).resolve().parent


class FakeWidget:
    def __init__(self, name):
        self._name = name

    def get_name(self):
        return self._name


class FakeAnchor:
    def __init__(self):
        self._widgets = []

    def add_widget(self, widget):
        self._widgets.append(widget)

    def get_widgets(self):
        return list(self._widgets)


class FakeIter:
    def __init__(self, buf, offset):
        self._buf = buf
        self._offset = offset

    def equal(self, other):
        return self._offset == other._offset

    def get_offset(self):
        return self._offset

    def get_child_anchor(self):
        item = self._buf._items[self._offset]
        return item if isinstance(item, FakeAnchor) else None

    def get_char(self):
        item = self._buf._items[self._offset]
        return "\ufffc" if isinstance(item, FakeAnchor) else item

    def forward_char(self):
        if self._offset >= len(self._buf._items):
            return False
        self._offset += 1
        return True


class FakeTextBuffer:
    def __init__(self):
        self._items = []

    def get_start_iter(self):
        return FakeIter(self, 0)

    def get_end_iter(self):
        return FakeIter(self, len(self._items))

    def insert(self, it, text, length=-1):
        assert length == -1
        chars = list(text)
        self._items[it._offset : it._offset] = chars
        it._offset += len(chars)

    def create_child_anchor(self, it):
        anchor = FakeAnchor()
        self._items.insert(it._offset, anchor)
        it._offset += 1
        return anchor

    def plain_text(self):
        return "".join(item for item in self._items if isinstance(item, str))


class FakeTextView:
    def __init__(self):
        self._buffer = FakeTextBuffer()
        self._direction = "NONE"

    def get_buffer(self):
        return self._buffer

    def set_direction(self, direction):
        self._direction = direction

    def get_direction(self):
        return self._direction

    def add_child_at_anchor(self, widget, anchor):
        anchor.add_widget(widget)


class CaptureUnitTests(unittest.TestCase):
    def test_source_ui_and_authored_json_align(self):
        objects = capture.parse_source_ui()
        authored = capture.load_authored()
        self.assertIn("inline-view", objects)
        self.assertEqual(objects["inline-view"]["class"], "GtkTextView")
        self.assertEqual(objects["inline-view"]["properties"]["editable"], "false")
        self.assertEqual(objects["inline-view"]["properties"]["cursor-visible"], "false")
        self.assertEqual(objects["inline-view"]["properties"]["wrap-mode"], "none")

        widget_id = authored["widget"]["id"]
        self.assertIn(widget_id, objects)
        self.assertEqual(objects[widget_id]["class"], "GtkDrawingArea")
        self.assertEqual(objects[widget_id]["properties"]["name"], widget_id)
        self.assertEqual(int(objects[widget_id]["properties"]["width-request"]), authored["widget"]["width"])
        self.assertEqual(int(objects[widget_id]["properties"]["height-request"]), authored["widget"]["height"])

        css = capture.build_css(authored)
        self.assertIn("textview text", css)
        self.assertIn(f"#{widget_id}", css)
        self.assertIn(authored["widget"]["color"], css)

    def test_extract_and_independent_realization_round_trip_with_real_lower_mjs(self):
        authored = capture.load_authored()
        source_view = FakeTextView()
        capture.populate_authored_text_view(
            source_view,
            authored,
            lambda name: FakeWidget(name) if name == "chip" else None,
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
        self.assertEqual(extracted["values"]["direction"], "ltr")
        self.assertEqual(
            extracted["values"]["runs"],
            [
                {"kind": "text", "text": "Left "},
                {"kind": "anchor", "widget": "chip"},
                {"kind": "text", "text": " Right "},
            ],
        )
        self.assertEqual(extracted["anchors"][0]["offset"], 5)

        with tempfile.TemporaryDirectory(prefix="gtk-flow-inline-py-") as tmp:
            root = Path(tmp)
            for width in (390, 1440):
                for scale in (1, 2):
                    case = root / f"{width}-{scale}"
                    case.mkdir()
                    (case / "read.json").write_text(
                        json.dumps({"operation": extracted["operation"], "values": extracted["values"]}) + "\n",
                        encoding="utf-8",
                    )

            proc = subprocess.run(
                ["node", str(HERE / "lower.mjs"), str(root)],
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
                view = FakeTextView()
                anchors = capture.realize_into_text_view(
                    view,
                    lowered[mode],
                    lambda name: FakeWidget(name) if name == "chip" else None,
                    "LTR",
                    "RTL",
                )
                re_extracted = capture.extract_from_text_view(view, "LTR", "RTL")
                realized[mode] = {
                    "text": view.get_buffer().plain_text(),
                    "offset": anchors[0]["offset"],
                    "widget": anchors[0]["widget"],
                    "direction": re_extracted["values"]["direction"],
                    "runs": re_extracted["values"]["runs"],
                }

            self.assertEqual(realized["target"], realized["repeat"])
            self.assertEqual(realized["target"]["runs"], extracted["values"]["runs"])
            self.assertEqual(realized["target"]["offset"], 5)
            self.assertEqual(realized["moved"]["offset"], 12)
            self.assertNotEqual(realized["moved"]["offset"], realized["repeat"]["offset"])
            self.assertEqual(realized["moved"]["text"], realized["repeat"]["text"])
            self.assertEqual(realized["moved"]["direction"], realized["repeat"]["direction"])
            self.assertEqual(realized["moved"]["widget"], "chip")

    def test_realize_rejects_wrong_operation_or_unknown_widget(self):
        view = FakeTextView()
        with self.assertRaises(ValueError):
            capture.realize_into_text_view(
                view,
                {"operation": "box-allocate", "fields": {"direction": "ltr", "runs": []}},
                lambda name: FakeWidget(name),
                "LTR",
                "RTL",
            )
        with self.assertRaises(KeyError):
            capture.realize_into_text_view(
                view,
                {
                    "operation": "text-child-anchor",
                    "fields": {
                        "direction": "ltr",
                        "runs": [{"kind": "anchor", "widget": "missing"}],
                    },
                },
                lambda name: None,
                "LTR",
                "RTL",
            )


if __name__ == "__main__":
    unittest.main()
