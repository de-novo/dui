from pathlib import Path
import unittest

import capture

HERE = Path(__file__).resolve().parent


class FakeStateFlags:
    ACTIVE = 1 << 0
    PRELIGHT = 1 << 1
    SELECTED = 1 << 2
    INSENSITIVE = 1 << 3
    INCONSISTENT = 1 << 4
    FOCUSED = 1 << 5
    BACKDROP = 1 << 6
    DIR_LTR = 1 << 7
    DIR_RTL = 1 << 8
    LINK = 1 << 9
    VISITED = 1 << 10
    CHECKED = 1 << 11
    DROP_ACTIVE = 1 << 12
    FOCUS_VISIBLE = 1 << 13
    FOCUS_WITHIN = 1 << 14


class FakeRect:
    def __init__(self, x, y, w, h):
        self.x = x
        self.y = y
        self.width = w
        self.height = h

    def get_x(self):
        return self.x

    def get_y(self):
        return self.y

    def get_width(self):
        return self.width

    def get_height(self):
        return self.height


class FakeLayout:
    def __init__(self, text):
        self._text = text

    def get_pixel_extents(self):
        w = len(self._text) * 8
        return FakeRect(0, 2, w, 14), FakeRect(0, 0, w, 19)


class FakeBuffer:
    def __init__(self, text=""):
        self._text = text

    def get_text(self):
        return self._text

    def get_length(self):
        return len(self._text)


class FakeGType:
    def __init__(self, name):
        self.name = name


class FakeText:
    __gtype__ = FakeGType("GtkText")

    def __init__(self, text="", placeholder=None, sensitive=True, editable=True):
        self._buf = FakeBuffer(text)
        self._placeholder = placeholder
        self._sensitive = sensitive
        self._editable = editable
        self._focusable = True
        self._can_focus = True
        self._has_focus = False
        self._is_focus = False
        self._selection = (False, 0, 0)
        self._pos = 0

    def get_name(self):
        return "fake-text"

    def get_buffer(self):
        return self._buf

    def get_text(self):
        return self._buf.get_text()

    def set_text(self, value):
        self._buf = FakeBuffer(value)

    def get_text_length(self):
        return len(self._buf.get_text())

    def get_placeholder_text(self):
        return self._placeholder

    def set_placeholder_text(self, text):
        self._placeholder = text

    def get_sensitive(self):
        return self._sensitive

    def is_sensitive(self):
        return self._sensitive

    def set_sensitive(self, value):
        self._sensitive = bool(value)

    def get_editable(self):
        return self._editable

    def set_editable(self, value):
        self._editable = bool(value)

    def get_focusable(self):
        return self._focusable

    def get_can_focus(self):
        return self._can_focus

    def has_focus(self):
        return self._has_focus

    def is_focus(self):
        return self._is_focus

    def get_state_flags(self):
        flags = FakeStateFlags.DIR_LTR
        if not self._sensitive:
            flags |= FakeStateFlags.INSENSITIVE
        if self._has_focus:
            flags |= FakeStateFlags.FOCUSED
        return flags

    def get_selection_bounds(self):
        return self._selection

    def select_region(self, start, end):
        self._selection = (start != end, start, end)

    def get_position(self):
        return self._pos

    def set_position(self, pos):
        self._pos = pos

    def get_css_name(self):
        return "text"

    def get_css_classes(self):
        return []

    def get_first_child(self):
        return None

    def get_visibility(self):
        return True

    def get_overwrite_mode(self):
        return False

    def get_max_length(self):
        return 0

    def get_width_chars(self):
        return 12

    def get_alignment(self):
        return 0.0

    def get_propagate_text_width(self):
        return False

    def get_truncate_multiline(self):
        return True

    def get_im_module(self):
        return None

    def compute_cursor_extents(self, pos):
        rect = FakeRect(12 + pos * 8, 12, 0, 19)
        return rect, rect

    def create_pango_layout(self, text):
        return FakeLayout(text)


class FakeEntry:
    __gtype__ = FakeGType("GtkEntry")


class FakeWindow:
    def __init__(self, focus=None, active=False):
        self._focus = focus
        self._active = active

    def get_focus(self):
        return self._focus

    def is_active(self):
        return self._active


class CaptureHelperTests(unittest.TestCase):
    def test_authored_and_source_ui_align_and_use_standalone_gtk_text(self):
        authored = capture.load_authored()
        objects = capture.parse_source_ui()
        self.assertIn("text-primary", objects)
        self.assertIn("text-empty", objects)
        self.assertEqual(objects["text-primary"]["class"], "GtkText")
        self.assertEqual(objects["text-empty"]["class"], "GtkText")
        self.assertEqual(objects["text-primary"]["properties"]["text"], authored["primary"]["value"])
        self.assertEqual(objects["text-primary"]["properties"]["placeholder-text"], authored["primary"]["hint"])
        self.assertEqual(objects["text-primary"]["properties"]["sensitive"], "true")
        self.assertEqual(objects["text-primary"]["properties"]["editable"], "true")
        self.assertEqual(objects["text-empty"]["properties"]["text"], "")
        self.assertEqual(objects["text-empty"]["properties"]["placeholder-text"], authored["empty"]["hint"])
        css = capture.build_css(authored)
        self.assertIn("#stage { padding: 16px; }", css)
        self.assertIn("text > placeholder {", css)
        self.assertIn("text:disabled {", css)
        self.assertIn("text:disabled > placeholder {", css)
        self.assertIn("caret-color: #e11d48;", css)

    def test_extract_reads_live_gtk_text_and_rejects_gtk_entry(self):
        widget = FakeText(text="Ada 42", placeholder="Enter name", sensitive=True, editable=True)
        settings = {"gtkCursorBlink": False, "gtkEntrySelectOnFocus": False, "gtkKeynavUseCaret": False}
        out = capture.extract_from_text_widget(
            widget,
            FakeText,
            FakeEntry,
            FakeStateFlags,
            window=FakeWindow(focus=None, active=False),
            settings_snapshot=settings,
        )
        self.assertEqual(out["operation"], "Gtk.Text")
        self.assertEqual(out["values"], {"value": "Ada 42", "hint": "Enter name", "enabled": True})
        ts = out["textState"]
        self.assertEqual(ts["widgetGType"], "GtkText")
        self.assertEqual(ts["isGtkEntry"], False)
        self.assertEqual(ts["sensitive"], True)
        self.assertEqual(ts["editable"], True)
        self.assertEqual(ts["hasInsensitiveFlag"], False)
        self.assertEqual(ts["hasFocus"], False)
        self.assertEqual(ts["selection"]["hasSelection"], False)
        self.assertEqual(ts["caretExpectedVisible"], False)
        self.assertEqual(ts["cursorExtents"]["advancePx"], 48)
        self.assertEqual(ts["referencePlaceholderExtents"]["ink"][2], 80)

        with self.assertRaises(TypeError):
            capture.extract_from_text_widget(FakeEntry(), FakeText, FakeEntry, FakeStateFlags)

    def test_realize_distinguishes_sensitive_vs_editable_and_validates_inputs(self):
        disabled_plan = {
            "operation": "single-line-text",
            "fields": {"value": "Ada 42", "hint": "Enter name", "enabled": False},
            "platformFields": {},
            "diagnostics": [],
        }
        w_disabled = FakeText()
        capture.realize_into_text_widget(w_disabled, disabled_plan, FakeText, FakeEntry)
        self.assertEqual(w_disabled.get_sensitive(), False)
        self.assertEqual(w_disabled.get_editable(), True)
        out_disabled = capture.extract_from_text_widget(w_disabled, FakeText, FakeEntry, FakeStateFlags)
        self.assertEqual(out_disabled["textState"]["hasInsensitiveFlag"], True)
        self.assertEqual(out_disabled["textState"]["editable"], True)

        readonly_plan = {
            "operation": "single-line-text",
            "fields": {"value": "Ada 42", "hint": "Enter name", "enabled": True},
            "platformFields": {"editable": False},
            "diagnostics": [],
        }
        w_readonly = FakeText()
        capture.realize_into_text_widget(w_readonly, readonly_plan, FakeText, FakeEntry)
        self.assertEqual(w_readonly.get_sensitive(), True)
        self.assertEqual(w_readonly.get_editable(), False)
        out_readonly = capture.extract_from_text_widget(w_readonly, FakeText, FakeEntry, FakeStateFlags)
        self.assertEqual(out_readonly["textState"]["hasInsensitiveFlag"], False)
        self.assertEqual(out_readonly["textState"]["sensitive"], True)
        self.assertEqual(out_readonly["textState"]["editable"], False)

        blank_plan = {
            "operation": "single-line-text",
            "fields": {"value": "", "hint": "", "enabled": True},
            "platformFields": {},
        }
        w_blank = FakeText(text="old", placeholder="old hint")
        capture.realize_into_text_widget(w_blank, blank_plan, FakeText, FakeEntry)
        self.assertEqual(w_blank.get_text(), "")
        self.assertIsNone(w_blank.get_placeholder_text())

        with self.assertRaises(ValueError):
            capture.realize_into_text_widget(
                FakeText(),
                {"operation": "single-line-text", "fields": {"value": "a\nb", "hint": "", "enabled": True}},
                FakeText,
                FakeEntry,
            )
        with self.assertRaises(TypeError):
            capture.realize_into_text_widget(FakeEntry(), blank_plan, FakeText, FakeEntry)


if __name__ == "__main__":
    unittest.main()
