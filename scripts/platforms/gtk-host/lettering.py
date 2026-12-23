"""How GTK draws a cursor, a missing glyph, a highlight and the glyphs of each font setting.

Every answer is what the public API tells about the text and the pixels of a picture at one
pixel per point.
"""
import base64
import hashlib
import zlib

from gi.repository import Gdk, Gtk, Pango

import facts
from capture import settle

ROOM = 24
WORDS = "Hamburgefonts AV 0123 fi"
RATIOS = (0.0, 0.04, 0.2, 0.5, 1.5)
MISSING = {"bmp": "a\u6f22b", "astral": "a\U0001f9ffb", "private": "a\ue123b"}
HINT_STYLES = ("hintnone", "hintslight", "hintmedium", "hintfull")
RED, GREEN = "#ff0000", "#00ff00"


def rgba(text):
    color = Gdk.RGBA()
    color.parse(text)
    return color


def stand(stage, widget, width, height):
    widget.set_size_request(width, height)
    widget.set_halign(Gtk.Align.START)
    widget.set_valign(Gtk.Align.START)
    stage.room.append(widget)
    settle(stage.window)


class Shot:
    """The pixels of a widget at one pixel per point."""

    def __init__(self, eye, widget, width, height):
        self.width, self.height = width, height
        read = eye.pixels(widget, width, height)
        self.data, self.stride = read if read else (bytes(4 * width * height), 4 * width)

    def pixel(self, x, y):
        at = y * self.stride + 4 * x
        return self.data[at:at + 4]

    def differs(self, other):
        """The box of the pixels that are not the same in both, or none."""
        found = [(x, y) for y in range(self.height) for x in range(self.width) if self.pixel(x, y) != other.pixel(x, y)]
        if not found:
            return None
        left, top = min(x for x, _ in found), min(y for _, y in found)
        return facts.box(left, top, max(x for x, _ in found) - left + 1, max(y for _, y in found) - top + 1)

    def column(self, x):
        """`[[color, count], ...]` from the top down."""
        runs = []
        for y in range(self.height):
            seen = self.pixel(x, y).hex()
            if runs and runs[-1][0] == seen:
                runs[-1][1] += 1
            else:
                runs.append([seen, 1])
        return runs

    def packed(self, box=None):
        """The pixels, packed; equal pictures have the same `sum`."""
        x, y, width, height = box or (0, 0, self.width, self.height)
        plain = b"".join(bytes(self.pixel(left, top)) for top in range(y, y + height) for left in range(x, x + width))
        return {"width": width, "height": height, "sum": hashlib.sha256(plain).hexdigest()[:16],
                "rgba": base64.b64encode(zlib.compress(plain, 9)).decode()}


def cursor(stage, eye, make, size, ratio):
    """The box of the cursor: what changes in the picture when the field hides it."""
    Gtk.Settings.get_default().props.gtk_cursor_aspect_ratio = ratio
    widget = make(size)
    stand(stage, widget, 160, 90)
    target = widget if isinstance(widget, Gtk.TextView) else widget.get_delegate()
    target.grab_focus()
    settle(stage.window)
    with_it = Shot(eye, widget, 160, 90)
    focused = target.has_focus()
    # A field without the focus has no cursor.
    stage.window.set_focus(None)
    settle(stage.window)
    without = Shot(eye, widget, 160, 90)
    shown = with_it.differs(without)
    strong, _ = target.get_cursor_locations(None) if isinstance(target, Gtk.TextView) else target.compute_cursor_extents(0)
    asked = facts.box(strong.x, strong.y, strong.width, strong.height) if isinstance(target, Gtk.TextView) else \
        facts.box(strong.origin.x, strong.origin.y, strong.size.width, strong.size.height)
    return {"focused": focused, "changed": shown, "api": asked, "rows": [with_it.pixel(x, 45).hex() for x in range(0, 40)],
            "picture": with_it.packed((0, 0, 40, 90))}


def entry(size):
    widget = Gtk.Entry()
    attributes = Pango.AttrList()
    attributes.insert(Pango.attr_size_new(size * Pango.SCALE))
    widget.set_attributes(attributes)
    # Without its frame only the cursor depends on the focus.
    widget.set_has_frame(False)
    return widget


def tagged(text, size, **properties):
    """A text view whose whole text has one tag."""
    view = Gtk.TextView(editable=False, cursor_visible=False)
    buffer = view.get_buffer()
    buffer.set_text(text)
    tag = buffer.create_tag("one", size=size * Pango.SCALE, **properties)
    buffer.apply_tag(tag, *buffer.get_bounds())
    return view


def text_area(size):
    view = Gtk.TextView()
    view.get_buffer().create_tag("one", size=size * Pango.SCALE)
    return view


def place(view, at):
    found = view.get_iter_location(view.get_buffer().get_iter_at_offset(at))
    return facts.box(found.x, found.y, found.width, found.height)


def missing(stage, eye, text, size, fallback):
    """The room and the picture of a character that the font does not have."""
    view = tagged(text, size, fallback=fallback)
    stand(stage, view, 160, 90)
    boxes = [place(view, at) for at in range(3)]
    own = boxes[1]
    room = (max(int(own["x"]) - 1, 0), 0, min(int(own["width"]) + 3, 100), min(int(own["height"]) + 2, 90))
    return {"places": boxes, "picture": Shot(eye, view, 160, 90).packed(room)}


def highlight(stage, eye, full, spacing, height):
    """The columns of a highlighted text through a gap between its letters and a line that wraps."""
    view = Gtk.TextView(editable=False, cursor_visible=False, wrap_mode=Gtk.WrapMode.WORD, **spacing)
    buffer = view.get_buffer()
    buffer.set_text("oo oo oo oo\noo oo")
    given = {} if height is None else {"line_height": height}
    marked = buffer.create_tag("marked", background_rgba=rgba(RED), background_full_height=full, foreground_rgba=rgba(RED), **given)
    first, last = buffer.get_bounds()
    buffer.apply_tag(marked, first, last)
    # A larger letter makes the first line higher than the text around it.
    large = buffer.create_tag("large", size=24 * Pango.SCALE)
    buffer.apply_tag(large, first, buffer.get_iter_at_offset(1))
    stand(stage, view, 60, 160)
    shot = Shot(eye, view, 60, 160)
    lines = []
    here = buffer.get_start_iter()
    while True:
        top, tall = view.get_line_yrange(here)
        lines.append([top, tall])
        if not here.forward_line():
            break
    return {"lines": lines, "places": [place(view, at) for at in range(buffer.get_char_count())],
            "columns": {str(x): shot.column(x) for x in (2, 12, 20, 40)}}


def lettered(stage, eye, size, settings):
    """The advances and the picture of a text under some font settings."""
    props = Gtk.Settings.get_default().props
    for name, value in settings.items():
        setattr(props, name, value)
    settle(stage.window)
    widget = Gtk.Label(label=WORDS)
    attributes = Pango.AttrList()
    attributes.insert(Pango.attr_size_new(int(size * Pango.SCALE)))
    widget.set_attributes(attributes)
    widget.set_halign(Gtk.Align.START)
    widget.set_valign(Gtk.Align.START)
    stage.room.append(widget)
    settle(stage.window)
    layout = widget.get_layout()
    starts = [layout.index_to_pos(at).x for at in range(len(WORDS))]
    _, logical = layout.get_extents()
    return {"widget": [widget.get_width(), widget.get_height()], "width": logical.width, "height": logical.height,
            "baseline": layout.get_baseline(), "starts": starts,
            "picture": Shot(eye, widget, widget.get_width() + 2, widget.get_height()).packed()}


def cases():
    """Name and arguments of each question."""
    for name, make in (("entry", entry), ("text-view", text_area)):
        for size in (11, 30) if name == "entry" else (11,):
            for ratio in RATIOS:
                yield f"cursor/{name}/{size}/{ratio}", cursor, (make, size, ratio)
    for name, text in MISSING.items():
        for size in (11, 24):
            for fallback in (False, True):
                yield f"missing/{name}/{size}/{fallback}", missing, (text, size, fallback)
    spacings = {"none": {}, "spaced": {"pixels_above_lines": 10, "pixels_below_lines": 6, "pixels_inside_wrap": 4}}
    for full in (False, True):
        for name, spacing in spacings.items():
            for height in (None, 1.5):
                yield f"highlight/{full}/{name}/{height}", highlight, (full, spacing, height)
    yield from fonts()


def fonts():
    rendering = [Gtk.FontRendering.AUTOMATIC, Gtk.FontRendering.MANUAL]
    for size in (11, 13.5):
        for mode in rendering:
            for metrics in (False, True):
                for hinting in (0, 1):
                    for style in HINT_STYLES if hinting else HINT_STYLES[:1]:
                        given = {"gtk_font_rendering": mode, "gtk_hint_font_metrics": metrics, "gtk_xft_hinting": hinting,
                                 "gtk_xft_hintstyle": style, "gtk_xft_antialias": 1}
                        yield f"font/{size}/{mode.value_nick}/metrics-{metrics}/hinting-{hinting}/{style}", lettered, (size, given)
