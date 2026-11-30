import json
from pathlib import Path
import unittest

import capture

HERE = Path(__file__).resolve().parent
DIRECTION_MAP = {"ltr": "LTR", "rtl": "RTL", "none": "NONE"}
STYLE_MAP = {"normal": "NORMAL", "italic": "ITALIC", "oblique": "OBLIQUE"}
ATTR_TYPE_MAP = {"font_desc": "FONT_DESC", "language": "LANGUAGE"}
PANGO_DIR_MAP = {0: "ltr", 1: "rtl", 6: "neutral"}


class FakeRect:
    def __init__(self, x, y, width, height):
        self.x = x
        self.y = y
        self.width = width
        self.height = height


class FakeFontDesc:
    def __init__(self, family="", size=0, absolute=True, weight=400, style="NORMAL"):
        self._family = family
        self._size = int(size)
        self._absolute = bool(absolute)
        self._weight = int(weight)
        self._style = style

    def set_family(self, family):
        self._family = family

    def get_family(self):
        return self._family

    def set_absolute_size(self, size):
        self._size = int(size)
        self._absolute = True

    def set_size(self, size):
        self._size = int(size)
        self._absolute = False

    def get_size(self):
        return self._size

    def get_size_is_absolute(self):
        return self._absolute

    def set_weight(self, weight):
        self._weight = int(weight)

    def get_weight(self):
        return self._weight

    def set_style(self, style):
        self._style = style

    def get_style(self):
        return self._style

    def to_string(self):
        unit = "px" if self._absolute else ""
        size = self._size / 1024.0
        size_s = str(int(size)) if size.is_integer() else str(size)
        return f"{self._family} {size_s}{unit}".strip()


class FakeLanguage:
    def __init__(self, tag):
        self._tag = str(tag).lower()

    def to_string(self):
        return self._tag


class FakeAttrKlass:
    def __init__(self, atype):
        self.type = atype


class FakeFontDescAttr:
    def __init__(self, desc):
        self.klass = FakeAttrKlass("FONT_DESC")
        self.desc = desc

    def as_font_desc(self):
        return self


class FakeLanguageAttr:
    def __init__(self, lang):
        self.klass = FakeAttrKlass("LANGUAGE")
        self.value = lang

    def as_language(self):
        return self


class FakeAttrList:
    def __init__(self):
        self._attrs = []

    def insert(self, attr):
        self._attrs.append(attr)

    def get_attributes(self):
        return list(self._attrs)

    def to_string(self):
        parts = []
        for a in self._attrs:
            if a.klass.type == "FONT_DESC":
                parts.append(f'0 -1 font-desc "{a.desc.to_string()}"')
            elif a.klass.type == "LANGUAGE":
                parts.append(f"0 -1 language {a.value.to_string()}")
        return ", ".join(parts)


class FakeFont:
    def __init__(self, family, size_px, weight=400, style="NORMAL"):
        self._abs = FakeFontDesc(family, size_px * 1024, True, weight, style)
        self._pt = FakeFontDesc(family, round(size_px * 0.75 * 1024), False, weight, style)

    def describe(self):
        return self._pt

    def describe_with_absolute_size(self):
        return self._abs


class FakeGlyphGeom:
    def __init__(self, width):
        self.width = width
        self.x_offset = 0
        self.y_offset = 0


class FakeGlyphInfo:
    def __init__(self, glyph_id, width):
        self.glyph = glyph_id
        self.geometry = FakeGlyphGeom(width)


class FakeGlyphString:
    def __init__(self, glyphs):
        self.glyphs = glyphs
        self.num_glyphs = len(glyphs)

    def get_width(self):
        return sum(g.geometry.width for g in self.glyphs)


class FakeAnalysis:
    def __init__(self, level, font, language, script="latin"):
        self.level = level
        self.font = font
        self.language = FakeLanguage(language)
        self.script = script


class FakeItem:
    def __init__(self, offset, length, num_chars, analysis):
        self.offset = offset
        self.length = length
        self.num_chars = num_chars
        self.analysis = analysis


class FakeRun:
    def __init__(self, item, glyphs, rect):
        self.item = item
        self.glyphs = glyphs
        self._rect = rect


class FakeIter:
    def __init__(self, runs):
        self._runs = list(runs) + [None]
        self._index = 0

    def get_run_readonly(self):
        return self._runs[self._index]

    def get_run_extents(self):
        run = self._runs[self._index]
        return run._rect, run._rect

    def next_run(self):
        if self._index + 1 < len(self._runs):
            self._index += 1
            return True
        return False


class FakeLine:
    def __init__(self, resolved_dir):
        self._dir = resolved_dir

    def get_resolved_direction(self):
        return self._dir


class FakeContext:
    def __init__(self, font_desc, language="c", base_dir=0):
        self._font = font_desc
        self._lang = FakeLanguage(language)
        self._base_dir = base_dir

    def get_font_description(self):
        return self._font

    def get_language(self):
        return self._lang

    def get_base_dir(self):
        return self._base_dir


class FakeLayout:
    def __init__(self, text, context, runs, char_rects, auto_dir=True, resolved_dir=0, attrs=None):
        self._text = text
        self._context = context
        self._runs = runs
        self._char_rects = char_rects
        self._auto_dir = auto_dir
        self._resolved_dir = resolved_dir
        self._attrs = attrs

    def get_text(self):
        return self._text

    def get_context(self):
        return self._context

    def get_auto_dir(self):
        return self._auto_dir

    def set_auto_dir(self, value):
        self._auto_dir = bool(value)

    def get_line_count(self):
        return 1

    def get_unknown_glyphs_count(self):
        return 0

    def get_baseline(self):
        return 16 * 1024

    def get_extents(self):
        return FakeRect(1 * 1024, 2 * 1024, 140 * 1024, 18 * 1024), FakeRect(0, 0, 144 * 1024, 22 * 1024)

    def get_pixel_extents(self):
        return FakeRect(1, 2, 140, 18), FakeRect(0, 0, 144, 22)

    def get_line_readonly(self, index):
        assert index == 0
        return FakeLine(self._resolved_dir)

    def get_direction(self, _index):
        return self._resolved_dir

    def get_iter(self):
        return FakeIter(self._runs)

    def index_to_pos(self, byte_index):
        return self._char_rects[byte_index]

    def get_attributes(self):
        return self._attrs


class FakeLabel:
    def __init__(self, context=None, layout=None):
        self._text = ""
        self._use_markup = False
        self._use_underline = False
        self._attrs = None
        self._direction = "LTR"
        self._context = context or FakeContext(FakeFontDesc("sans-serif", 12 * 1024, True, 400, "NORMAL"), "c", 0)
        self._layout = layout
        self._offsets = (0, 0)

    def set_use_markup(self, v):
        self._use_markup = bool(v)

    def get_use_markup(self):
        return self._use_markup

    def set_use_underline(self, v):
        self._use_underline = bool(v)

    def get_use_underline(self):
        return self._use_underline

    def set_text(self, text):
        self._text = text

    def get_text(self):
        return self._text

    def set_attributes(self, attrs):
        self._attrs = attrs

    def get_attributes(self):
        return self._attrs

    def set_direction(self, d):
        self._direction = d
        self._context._base_dir = 1 if d == "RTL" else 0

    def get_direction(self):
        return self._direction

    def get_pango_context(self):
        return self._context

    def get_layout(self):
        return self._layout

    def get_layout_offsets(self):
        return self._offsets


PANGO_FACTORY = {
    "new_font_desc": FakeFontDesc,
    "new_attr_list": FakeAttrList,
    "attr_font_desc_new": FakeFontDescAttr,
    "attr_language_new": FakeLanguageAttr,
    "language_from_string": FakeLanguage,
    "weight": int,
}


class CaptureUnitTests(unittest.TestCase):
    def test_authored_and_source_ui_match(self):
        authored = capture.load_authored(HERE / "authored.json")
        ui = capture.parse_source_ui(HERE / "source.ui")
        self.assertIn(authored["primaryLabelId"], ui)
        self.assertIn(authored["neutralLabelId"], ui)

        primary = ui[authored["primaryLabelId"]]
        self.assertEqual(primary["class"], "GtkLabel")
        self.assertEqual(primary["properties"]["label"], authored["primary"]["text"])
        self.assertEqual(primary["properties"]["use-markup"], "false")
        self.assertEqual(primary["properties"]["use-underline"], "false")
        attr_map = {a["name"]: a["value"] for a in primary["attributes"]}
        self.assertEqual(attr_map["font-desc"], "DejaVu Sans 18px")
        self.assertEqual(attr_map["language"], authored["primary"]["language"])

        neutral = ui[authored["neutralLabelId"]]
        self.assertEqual(neutral["class"], "GtkLabel")
        self.assertEqual(neutral["properties"]["label"], authored["neutral"]["text"])
        css = capture.build_css(authored)
        self.assertIn("font-size: 12px;", css)
        self.assertIn("#stage { padding: 16px; }", css)

    def test_extract_and_realize_round_trip(self):
        authored = capture.load_authored(HERE / "authored.json")
        plan = {
            "operation": "pango-layout",
            "fields": authored["primary"],
            "platformFields": {},
        }
        label = FakeLabel()
        realized = capture.realize_into_label(label, plan, DIRECTION_MAP, STYLE_MAP, PANGO_FACTORY)
        self.assertIsNone(realized["requestedAutoDir"])
        self.assertEqual(label.get_text(), authored["primary"]["text"])
        self.assertEqual(label.get_direction(), "LTR")

        extracted = capture.extract_from_label(
            label,
            DIRECTION_MAP,
            STYLE_MAP,
            ATTR_TYPE_MAP,
            default_direction="LTR",
        )
        self.assertEqual(extracted["operation"], "Gtk.Label")
        self.assertEqual(extracted["values"], authored["primary"])
        self.assertEqual(extracted["requested"]["fontSource"], "pango-attr-font-desc")
        self.assertEqual(extracted["requested"]["languageSource"], "pango-attr-language")
        self.assertEqual(extracted["requested"]["contextFont"]["size"], 12)
        self.assertEqual(extracted["requested"]["contextLanguage"], "c")

    def test_realize_carries_explicit_auto_dir_and_rejects_bad_ops(self):
        authored = capture.load_authored(HERE / "authored.json")
        plan = {
            "operation": "pango-layout",
            "fields": {**authored["primary"], "direction": "rtl"},
            "platformFields": {"pangoAutoDir": False},
        }
        label = FakeLabel()
        realized = capture.realize_into_label(label, plan, DIRECTION_MAP, STYLE_MAP, PANGO_FACTORY)
        self.assertIs(realized["requestedAutoDir"], False)
        self.assertEqual(label.get_direction(), "RTL")

        with self.assertRaises(ValueError):
            capture.realize_into_label(
                label,
                {"operation": "wrong-op", "fields": authored["primary"]},
                DIRECTION_MAP,
                STYLE_MAP,
                PANGO_FACTORY,
            )

    def test_inspect_label_layout_reads_runs_and_visual_order(self):
        text = "(1) Alpha / שלום"
        raw = text.encode("utf-8")
        hebrew_offset = len("(1) Alpha / ".encode("utf-8"))
        hebrew_len = len("שלום".encode("utf-8"))

        ctx = FakeContext(FakeFontDesc("sans-serif", 12 * 1024, True, 400, "NORMAL"), "c", 1)
        font_mono = FakeFont("DejaVu Sans Mono", 18)
        font_sans = FakeFont("DejaVu Sans", 18)

        # Simulate RTL resolved order: Hebrew run on left (x=0..40), Latin run on right (x=45..130)
        run_rtl = FakeRun(
            FakeItem(hebrew_offset, hebrew_len, 4, FakeAnalysis(1, font_sans, "en-us", "hebrew")),
            FakeGlyphString([FakeGlyphInfo(101 + i, 10 * 1024) for i in range(4)]),
            FakeRect(0, 0, 40 * 1024, 20 * 1024),
        )
        run_ltr = FakeRun(
            FakeItem(0, hebrew_offset, 12, FakeAnalysis(2, font_mono, "en-us", "latin")),
            FakeGlyphString([FakeGlyphInfo(20 + i, 7 * 1024) for i in range(12)]),
            FakeRect(45 * 1024, 0, 84 * 1024, 20 * 1024),
        )

        char_rects = {}
        cursor = 0
        for idx, ch in enumerate(text):
            if idx < 3:  # "(1)" on far right
                x = (110 + idx * 7) * 1024
                w = 7 * 1024
            elif idx < 12:  # " Alpha / " in middle
                x = (45 + (idx - 3) * 7) * 1024
                w = 7 * 1024
            else:  # "שלום" on far left, RTL negative width
                x = (40 - (idx - 12) * 10) * 1024
                w = -10 * 1024
            char_rects[cursor] = FakeRect(x, 0, w, 20 * 1024)
            cursor += len(ch.encode("utf-8"))

        layout = FakeLayout(text, ctx, [run_rtl, run_ltr], char_rects, auto_dir=False, resolved_dir=1)
        label = FakeLabel(context=ctx, layout=layout)
        label.set_text(text)
        label.set_direction("RTL")

        info = capture.inspect_label_layout(
            label,
            DIRECTION_MAP,
            STYLE_MAP,
            PANGO_DIR_MAP,
            lambda _t, _l: 0,
            default_direction="LTR",
            tokens=("(1)", "Alpha", "שלום"),
        )
        self.assertEqual(info["layoutSource"], "gtk_label_get_layout")
        self.assertIs(info["autoDir"], False)
        self.assertEqual(info["resolvedDirection"], "rtl")
        self.assertEqual(info["textStrongBaseDir"], "ltr")
        self.assertEqual(info["runLevels"], [1, 2])
        self.assertEqual(info["totalGlyphs"], 16)
        self.assertEqual(info["effectiveRunLanguages"], ["en-us"])
        self.assertEqual([f["family"] for f in info["effectiveRunFonts"]], ["DejaVu Sans", "DejaVu Sans Mono"])
        self.assertEqual(info["tokenVisualOrder"], ["שלום", "Alpha", "(1)"])
        self.assertNotIn("glyphs", info["runs"][0])


if __name__ == "__main__":
    unittest.main()
