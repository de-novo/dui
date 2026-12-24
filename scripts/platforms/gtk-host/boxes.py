"""Measures the box that GTK draws for a character without a glyph (`TextTag.fallback` false).

    boxes.py OUT --scale 1|2 [--theme libadwaita|gtk]

Writes OUT/boxes-N.json. Each case holds what the public API tells about the character, in
points, and the pixels of the text view around it. No public API tells the font of the digits,
so the families that Pango finds are listed beside them.
"""
import argparse
import json
import os

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gsk", "4.0")
from gi.repository import Gtk, Pango  # noqa: E402

import facts  # noqa: E402
from host import Stage  # noqa: E402
from lettering import Shot, place, rgba, stand  # noqa: E402
from motion import Eye  # noqa: E402

SIZES = (8, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 28, 32, 40, 48)
# Eights fill their cells. Two characters are for private use, so no font has them. The Han one
# stands in a run of its own script, whose line is not as high.
CODES = {"four": "\ue888", "six": "\U0010e888", "han": "\u8888"}
STYLES = {
    "bold": {"weight": 700},
    "italic": {"style": Pango.Style.ITALIC},
    "bold-italic": {"weight": 700, "style": Pango.Style.ITALIC},
}
FAMILIES = ("Adwaita Sans", "Adwaita Mono", "Sans", "Monospace")
# A pixel is 3/4 of a point at the 96 dots per inch of the host.
POINTS = 0.75


class Scaled:
    """An eye that sees each pixel of the screen, for a shot of a room in points."""

    def __init__(self, eye, scale):
        self.eye, self.scale = eye, scale

    def shot(self, widget, width, height):
        return Shot(self, widget, width * self.scale, height * self.scale)

    def pixels(self, widget, width, height):
        return self.eye.pixels(widget, width // self.scale, height // self.scale, self.scale)


def points(rect):
    return facts.box(*(value / Pango.SCALE for value in (rect.x, rect.y, rect.width, rect.height)))


def runs(layout):
    """The boxes and the font of each run, from the top left corner of the layout."""
    found, here = [], layout.get_iter()
    while True:
        run = here.get_run_readonly()
        if run is not None:
            ink, logical = here.get_run_extents()
            found.append({"at": here.get_index(), "ink": points(ink), "logical": points(logical),
                          "font": run.item.analysis.font.describe().to_string()})
        if not here.next_run():
            return found


def laid_out(view, text, size, given):
    """The same text in a layout of its own, which tells the baseline and the ink."""
    layout = view.create_pango_layout(text)
    font = layout.get_context().get_font_description().copy()
    font.set_size(size)
    if "family" in given:
        font.set_family(given["family"])
    if "weight" in given:
        font.set_weight(Pango.Weight(given["weight"]))
    if "style" in given:
        font.set_style(given["style"])
    layout.set_font_description(font)
    attributes = Pango.AttrList()
    attributes.insert(Pango.attr_fallback_new(False))
    layout.set_attributes(attributes)
    return {"unknown": layout.get_unknown_glyphs_count(), "baseline": layout.get_baseline() / Pango.SCALE, "runs": runs(layout)}


def measure(stage, eye, code, pixels, given):
    text, size = f"a{CODES[code]}b", round(pixels * POINTS * Pango.SCALE)
    view = Gtk.TextView(editable=False, cursor_visible=False)
    buffer = view.get_buffer()
    buffer.set_text(text)
    tag = buffer.create_tag("one", size=size, fallback=False, foreground_rgba=rgba("#000000"), **given)
    buffer.apply_tag(tag, *buffer.get_bounds())
    width, height = max(80, round(pixels * 5)), max(40, round(pixels * 3))
    stand(stage, view, width, height)
    top, tall = view.get_line_yrange(buffer.get_start_iter())
    try:
        layout = laid_out(view, text, size, given)
    except Exception as error:  # noqa: BLE001 - the picture is worth keeping without it
        layout = {"error": f"{type(error).__name__}: {error}"}
    return {"size": size / Pango.SCALE, "line": [top, tall], "places": [place(view, at) for at in range(len(text))],
            "layout": layout, "picture": eye.shot(view, width, height).packed()}


def cases():
    """Name and arguments of each case."""
    for code in CODES:
        # 11 points are 14.667 pixels.
        for pixels in (*SIZES, 11 / POINTS):
            yield f"{code}/{pixels:g}", (code, pixels, {})
        for pixels in (12, 16, 24):
            for name, given in STYLES.items():
                yield f"{code}/{pixels}/{name}", (code, pixels, given)
            for family in FAMILIES:
                yield f"{code}/{pixels}/{family}", (code, pixels, {"family": family})


def fonts(window):
    context = window.create_pango_context()
    resolved = {}
    for name in ("monospace", "sans", "serif"):
        font = context.load_font(Pango.FontDescription.from_string(f"{name} 11"))
        resolved[name] = font.describe().to_string() if font else None
    return {"families": sorted(family.get_name() for family in context.list_families()), "resolved": resolved}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("out")
    parser.add_argument("--scale", type=int, default=1)
    parser.add_argument("--theme", default="libadwaita")
    options = parser.parse_args()
    os.makedirs(options.out, exist_ok=True)
    Gtk.init()
    stage, plain = Stage(options.theme), Eye()
    stage.scheme(False)
    eye = Scaled(plain, options.scale)
    props = Gtk.Settings.get_default().props
    names = ("gtk_font_name", "gtk_font_rendering", "gtk_hint_font_metrics", "gtk_xft_hinting", "gtk_xft_hintstyle", "gtk_xft_antialias", "gtk_xft_dpi")
    found = {"gtk": [Gtk.get_major_version(), Gtk.get_minor_version(), Gtk.get_micro_version()], "pango": Pango.version_string(),
             "scale": options.scale, "windowScale": stage.window.get_scale_factor(), "fonts": fonts(stage.window),
             "settings": {name: getattr(getattr(props, name), "value_nick", getattr(props, name)) for name in names}, "cases": {}}
    path = os.path.join(options.out, f"boxes-{options.scale}.json")
    failed = 0
    for name, given in cases():
        try:
            found["cases"][name] = measure(stage, eye, *given)
        except Exception as error:  # noqa: BLE001 - one case must not end the others
            found["cases"][name] = {"error": f"{type(error).__name__}: {error}"}
            failed += 1
            print("boxes:", name, found["cases"][name]["error"])
        finally:
            stage.clear()
        # Each answer is kept as soon as it is there.
        with open(path, "w") as file:
            json.dump(found, file)
    plain.renderer.unrealize()
    print(f"boxes at scale {options.scale}: {len(found['cases'])} cases, {failed} failed")


if __name__ == "__main__":
    main()
