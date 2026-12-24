"""Draws one style value at a time, set through GTK's own API, with a visible effect.

    styles.py OUT --scale 1|2 [--theme libadwaita|gtk]

Next to its widget each case names the elements and the properties that the model needs, as the
facts of scripts/platforms/convert.mjs, so the comparison proves the converted value and not one
that was written for it. The facts go to OUT/styles-N.json and the pictures to OUT/pictures.
"""
import argparse
import json
import os

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gsk", "4.0")
from gi.repository import Gdk, Gtk, Pango  # noqa: E402

import facts  # noqa: E402
from answers import give_keyboard  # noqa: E402
from capture import MARGIN, Camera, settle  # noqa: E402
from host import Stage, rgba, shoot, system  # noqa: E402

BLUE, RED, SAND = "#204080", "#c04020", "#ffe8d0"
FAMILY = "Adwaita Sans"
# The font has an optical size axis that starts at 14 points and that Pango sets to the size of
# the text in points, so larger letters would be other glyphs. All texts here stay below that.
SIZES = {"small": 12, "large": 18}
# The size of a text tag counts in 1024ths of a point.
TAG_SIZES = {name: size * 3 // 4 * Pango.SCALE for name, size in {"small": 12, "large": 16}.items()}
ROOM, ANCHOR, CARD = (200, 140), (40, 20), (60, 30)
VIEW = (300, 60)

# Only what the cases ask for: no frame, no room of its own and no rounded corner.
PLAIN_CSS = f"""
.plain, .plain text, .plain viewport {{ background: none; border: none; padding: 0; margin: 0; min-height: 0; min-width: 0; box-shadow: none; outline: none; border-radius: 0; }}
.letters {{ font-family: "{FAMILY}"; font-size: {SIZES["large"]}px; font-weight: 400; letter-spacing: 0; color: {BLUE}; }}
.letters text {{ color: {BLUE}; font-weight: 400; }}
.small {{ font-size: {SIZES["small"]}px; }}
.large {{ font-size: {SIZES["large"]}px; }}
.red-caret, .red-caret text {{ caret-color: {RED}; }}
.sand {{ background-color: {SAND}; }}
.red {{ background-color: {RED}; }}
.blue {{ background-color: {BLUE}; }}
.plain scrollbar, .plain scrollbar trough, .plain scrollbar range, .plain junction {{ background: none; border: none; padding: 0; margin: 0; min-width: 0; min-height: 0; box-shadow: none; }}
.plain scrollbar slider {{ background: {RED}; border: none; border-radius: 0; margin: 0; padding: 0; min-width: 8px; min-height: 8px; box-shadow: none; }}
popover.card, popover.card > contents {{ background: none; border: none; padding: 0; margin: 0; min-width: 0; min-height: 0; box-shadow: none; border-radius: 0; }}
"""


def fact(path, value, unit=None):
    return {"path": path, "value": value, **({"unit": unit} if unit else {})}


def color(text):
    """A color as the bytes that a fact holds."""
    return [*bytes.fromhex(text[1:]), 255]


def element(tag, *given, children=(), **more):
    return {"tag": tag, "facts": list(given), **({"children": list(children)} if children else {}), **more}


def letters(size, *more):
    return [fact("Gtk.font-family", FAMILY), fact("Gtk.font-size", size, "px"), fact("Gtk.font-weight", 400), fact("Gtk.color", color(BLUE)), *more]


def styled(widget, *classes):
    for name in classes:
        widget.add_css_class(name)
    return widget


def sized(widget, width, height):
    widget.set_size_request(width, height)
    return widget


def request(width, height):
    return [fact("Widget.width-request", width, "px"), fact("Widget.height-request", height, "px")]


def label(name, *more):
    """The letters with a deep part in one of the two sizes, and the element for them."""
    widget = styled(Gtk.Label(label="xg", valign=Gtk.Align.BASELINE_FILL), "letters", name)
    return widget, element("Label", *letters(SIZES[name]), fact("Widget.valign", "baseline-fill"), *more, text="xg")


def boxed(widget, given, orientation, parts):
    for child, _ in parts:
        widget.append(child)
    return widget, element("Box", *given, orientation=orientation, children=[part for _, part in parts])


def row(position):
    """A row that is higher than its two labels, which share a baseline."""
    widget = styled(sized(Gtk.Box(baseline_position=getattr(Gtk.BaselinePosition, position.upper())), -1, 100), "plain", "sand")
    given = [fact("Box.baseline-position", position), fact("Widget.height-request", 100, "px"), fact("Gtk.background-color", color(SAND))]
    return boxed(widget, given, "horizontal", [label("small"), label("large")])


def beside(child):
    """A label beside a column of three, whose baseline is the one of the child it names."""
    column = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, baseline_child=child, valign=Gtk.Align.BASELINE_FILL)
    given = [fact("Box.baseline-child", child), fact("Widget.valign", "baseline-fill")]
    inner = boxed(column, given, "vertical", [label("small"), label("large"), label("small")])
    widget = styled(Gtk.Box(), "plain", "sand")
    return boxed(widget, [fact("Gtk.background-color", color(SAND))], "horizontal", [label("small"), inner])


def view(text):
    """A text view of the size of `VIEW`: on its own it asks for none."""
    widget = styled(sized(Gtk.TextView(editable=False, cursor_visible=False), *VIEW), "plain", "letters")
    widget.get_buffer().set_text(text)
    return widget


def viewed(*given, **more):
    return element("TextView", *letters(SIZES["large"]), *request(*VIEW), *given, **more)


def tabbed(alignments):
    stops = Pango.TabArray.new(len(alignments), True)
    listed = []
    for at, name in enumerate(alignments):
        position = 40 + 70 * at
        stops.set_tab(at, getattr(Pango.TabAlign, name.upper()), position)
        listed.append({"alignment": name, "location": position})
    text = "a\t" + "\t".join(["bit", "cost", "1.25", "end"][:len(alignments)])
    widget = view(text)
    widget.set_tabs(stops)
    return widget, viewed(fact("TextView.tabs", {"positionsInPixels": True, "tabs": listed}), text=text)


def marked(show):
    text = "a b\tc\u00a0d\u200be\nf"
    widget = view(text)
    tag = widget.get_buffer().create_tag("one", show_spaces=getattr(Pango.ShowFlags, show.replace("-", "_").upper()))
    widget.get_buffer().apply_tag(tag, *widget.get_buffer().get_bounds())
    return widget, viewed(children=[element("TextTag", fact("TextTag.show-spaces", show), text=text)])


def lacking():
    """A character that the font lacks, and no other font may lend."""
    text = "a\u6f22b"
    widget = view(text)
    tag = widget.get_buffer().create_tag("one", fallback=False)
    widget.get_buffer().apply_tag(tag, *widget.get_buffer().get_bounds())
    return widget, viewed(children=[element("TextTag", fact("TextTag.fallback", False), text=text)])


def highlighted(full):
    """A small highlighted text beside a large one, which makes the line high."""
    widget = view("small LARGE")
    buffer = widget.get_buffer()
    small = buffer.create_tag("small", size=TAG_SIZES["small"], background_rgba=rgba(SAND), background_full_height=full)
    large = buffer.create_tag("large", size=TAG_SIZES["large"])
    start, middle, end = buffer.get_start_iter(), buffer.get_iter_at_offset(6), buffer.get_end_iter()
    buffer.apply_tag(small, start, middle)
    buffer.apply_tag(large, middle, end)
    return widget, viewed(children=[
        element("TextTag", fact("TextTag.size", TAG_SIZES["small"]), fact("Gtk.background-color", color(SAND)), fact("TextTag.background-full-height", full), text="small "),
        element("TextTag", fact("TextTag.size", TAG_SIZES["large"]), text="LARGE"),
    ])


def field(ratio=None):
    """A field without decoration whose cursor stands before its text."""
    widget = styled(sized(Gtk.Text(text="Hello"), 160, -1), "plain", "letters", "red-caret")
    given = [fact("Widget.width-request", 160, "px"), *letters(SIZES["large"]), fact("Gtk.caret-color", color(RED))]
    if ratio:
        given.append(fact("Settings.gtk-cursor-aspect-ratio", ratio))
    return widget, element("input", *given, value="Hello", states=["focused"])


def scrolled(placement):
    """Bars that are always there, on the sides away from `placement`."""
    corner = getattr(Gtk.CornerType, placement.replace("-", "_").upper())
    always = Gtk.PolicyType.ALWAYS
    widget = styled(sized(Gtk.ScrolledWindow(window_placement=corner, hscrollbar_policy=always, vscrollbar_policy=always, overlay_scrolling=False), 120, 90), "plain", "sand")
    page = Gtk.Box()
    sized(page, 200, 200)
    widget.set_child(page)
    given = [*request(120, 90), fact("Gtk.background-color", color(SAND)), fact("ScrolledWindow.window-placement", placement),
             fact("ScrolledWindow.hscrollbar-policy", "always"), fact("ScrolledWindow.vscrollbar-policy", "always")]
    return widget, element("ScrolledWindow", *given, scrollbar={"thickness": 8, "color": RED}, children=[element("Box", *request(200, 200))])


def lettered(metrics):
    """Glyphs without hinting, whose advances are whole pixels when the metrics are hinted."""
    widget = styled(Gtk.Label(label="Hamburgefonts AV 0123 fi"), "letters")
    settings = [fact("Settings.gtk-font-rendering", "manual"), fact("Settings.gtk-xft-hinting", 0), fact("Settings.gtk-hint-font-metrics", metrics)]
    return widget, element("Label", *letters(SIZES["large"]), *settings, text="Hamburgefonts AV 0123 fi")


def opened(side):
    """An anchor in the middle of a room, and the card that opens beside it."""
    room = styled(sized(Gtk.CenterBox(), *ROOM), "plain", "sand")
    anchor = styled(sized(Gtk.Box(halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER), *ANCHOR), "blue")
    room.set_center_widget(anchor)
    card = styled(sized(Gtk.Box(), *CARD), "red")
    popover = styled(Gtk.Popover(position=getattr(Gtk.PositionType, side.upper()), has_arrow=False, autohide=False, child=card), "card")
    popover.set_parent(anchor)
    room.popover = popover
    tree = element("Room", *request(*ROOM), fact("Gtk.background-color", color(SAND)), children=[
        element("Anchor", *request(*ANCHOR), fact("Gtk.background-color", color(BLUE)), at={"left": 80, "top": 60}, anchors=True),
        element("Popover", *request(*CARD), fact("Gtk.background-color", color(RED)), fact("Popover.position", side), anchored=True),
    ])
    return room, tree


CASES = {
    **{f"baseline_{name}": ("Box(baseline-position)", row, (name,), {}) for name in ("top", "center", "bottom")},
    **{f"baseline_child_{child}": ("Box(baseline-child)", beside, (child,), {}) for child in (0, 1, 2)},
    "tabs_left": ("TextView(tabs)", tabbed, (("left", "left"),), {}),
    "tabs_aligned": ("TextView(tabs)", tabbed, (("center", "right", "decimal"),), {}),
    **{f"marks_{name.replace('-', '_')}": ("TextTag(show-spaces)", marked, (name,), {}) for name in ("spaces", "line-breaks", "ignorables")},
    "no_fallback": ("TextTag(fallback: false)", lacking, (), {}),
    "background_line": ("TextTag(background-full-height: true)", highlighted, (True,), {}),
    "background_glyphs": ("TextTag(background-full-height: false)", highlighted, (False,), {}),
    "caret_color": ("Text, caret-color", field, (), {}),
    "caret_ratio": ("Settings(gtk-cursor-aspect-ratio)", field, (0.2,), {"gtk_cursor_aspect_ratio": 0.2}),
    **{f"bars_{name.replace('-', '_')}": ("ScrolledWindow(window-placement)", scrolled, (name,), {}) for name in ("top-left", "top-right", "bottom-left", "bottom-right")},
    **{f"advances_{'whole' if metrics else 'exact'}": ("Settings(gtk-hint-font-metrics)", lettered, (metrics,), {
        "gtk_font_rendering": "manual", "gtk_xft_hinting": 0, "gtk_hint_font_metrics": metrics}) for metrics in (False, True)},
    **{f"popover_{name}": ("Popover(position)", opened, (name,), {}) for name in ("top", "bottom", "left", "right")},
}


def surface_place(widget, window):
    """Where the top left of a widget lies on the surface of its window."""
    _, found = widget.compute_bounds(window)
    left, top = window.get_surface_transform()
    return found.origin.x + left, found.origin.y + top


class Joined:
    """Draws a room and, over it, the popover that has a surface of its own."""

    def __init__(self, room, window):
        self.room, self.popover, self.window = room, room.popover, window

    def layers(self):
        popup = self.popover.get_surface()
        x, y = surface_place(self.room, self.window)
        left, top = self.popover.get_surface_transform()
        place = popup.get_position_x() + left - x, popup.get_position_y() + top - y
        size = self.popover.get_width(), self.popover.get_height()
        return [(Gtk.WidgetPaintable.new(self.popover), MARGIN + place[0], MARGIN + place[1], *size)], {"x": facts.number(place[0]), "y": facts.number(place[1]), "width": size[0], "height": size[1]}


def draw(camera, stage, name, out, dark):
    source, make, given, settings = CASES[name]
    props = Gtk.Settings.get_default().props
    before = {key: getattr(props, key) for key in settings}
    for key, value in settings.items():
        setattr(props, key, Gtk.FontRendering.MANUAL if value == "manual" else value)
    widget, tree = make(*given)
    for side in ("start", "end", "top", "bottom"):
        getattr(widget, f"set_margin_{side}")(MARGIN)
    # A widget narrower than the row it stands in keeps its own size.
    widget.set_halign(Gtk.Align.START)
    widget.set_valign(Gtk.Align.START)
    stage.room.append(widget)
    popover = getattr(widget, "popover", None)
    try:
        settle(stage.window)
        if popover:
            popover.popup()
            settle(popover)
        if "states" in tree:
            widget.grab_focus()
            widget.set_position(0)
            settle(stage.window)
        path = f"{out}/pictures/style-{name}-{'dark' if dark else 'light'}@{camera.scale}x.png"
        found = facts.bounds(widget, widget)
        if not (found["width"] and found["height"]):
            raise ValueError("the widget asks for no room")
        case = {"kind": "style", "variant": name, "source": source, "states": [], "tree": tree,
                "geometry": {"frame": {"width": found["width"], "height": found["height"]}}, "parts": {"labels": [] if isinstance(widget, (Gtk.TextView, Gtk.Text)) else facts.labels(widget)}}
        if popover:
            more, case["popover"] = Joined(widget, stage.window).layers()
            size = (found["width"] + 2 * MARGIN, found["height"] + 2 * MARGIN)
            paper = (Gtk.WidgetPaintable.new(stage.sheet), 0, 0, *size)
            camera.picture([paper, (Gtk.WidgetPaintable.new(widget), MARGIN, MARGIN, found["width"], found["height"]), *more], *size, path)
        else:
            shoot(camera, stage, stage.room, widget, path)
        if "states" in tree:
            case["focused"] = widget.has_focus()
        return case
    finally:
        if popover:
            popover.popdown()
            popover.unparent()
        stage.clear()
        for key, value in before.items():
            setattr(props, key, value)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("out")
    parser.add_argument("--scale", type=int, default=1)
    parser.add_argument("--theme", default="gtk", choices=["libadwaita", "gtk"])
    options = parser.parse_args()
    os.makedirs(f"{options.out}/pictures", exist_ok=True)
    Gtk.init()
    stage, camera = Stage(options.theme), Camera(options.scale)
    provider = Gtk.CssProvider()
    provider.load_from_string(PLAIN_CSS)
    Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_USER + 1)
    keyboard = give_keyboard(stage.window)
    found, failed = {}, {}
    for dark in (False, True):
        stage.scheme(dark)
        for name in CASES:
            scene = "dark" if dark else "light"
            try:
                drawn = draw(camera, stage, name, options.out, dark)
                case = found.setdefault(f"style-{name}", {**drawn, "scenes": {}})
                case["scenes"][scene] = {}
            except Exception as error:  # noqa: BLE001 - reported, and the run fails at the end
                failed[f"{name} {scene}"] = repr(error)
    camera.renderer.unrealize()
    with open(f"{options.out}/styles-{options.scale}.json", "w") as file:
        json.dump({"system": system(stage, options.theme, options.scale), "cases": found}, file)
    print(f"gtk styles: {len(found)} cases at {options.scale}x, keyboard: {keyboard}, {len(failed)} failed")
    for name, reason in failed.items():
        print(f"  {name}: {reason}")
    raise SystemExit(1 if failed else 0)


if __name__ == "__main__":
    main()
