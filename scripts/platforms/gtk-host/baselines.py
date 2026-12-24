"""Where each renderer of GTK puts the baseline of a text whose ascent is no whole pixel.

    baselines.py OUT --scale 1|2 [--theme libadwaita|gtk]

GSK_RENDERER names the renderer, as for any application. GTK takes another one when it does not
start, so the file is named after the asked one and holds the class of the one that drew. Writes
OUT/baselines-RENDERER-N.json: for each case the baseline that the public API tells, in points, and
the pixels of the text.
"""
import argparse
import json
import os

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, Gtk, Pango  # noqa: E402

from boxes import POINTS, Scaled, fonts  # noqa: E402
from host import Stage  # noqa: E402
from lettering import place, rgba, stand  # noqa: E402
from motion import Eye  # noqa: E402

# Different fractions of a pixel in the ascent. The size is in pixels.
SIZES = (11, 13, 14.667, 16, 18, 20, 24)
# A flat foot and a flat top show the place of the baseline best.
TEXTS = ("HHH", "Hamburgefonts")


class WindowEye(Eye):
    """Draws with the renderer that GTK chose for the window."""

    def __init__(self, window):
        self.renderer = window.get_renderer()


def measure(stage, eye, text, pixels):
    size = round(pixels * POINTS * Pango.SCALE)
    view = Gtk.TextView(editable=False, cursor_visible=False)
    buffer = view.get_buffer()
    buffer.set_text(text)
    tag = buffer.create_tag("one", size=size, family="Adwaita Sans", foreground_rgba=rgba("#000000"))
    buffer.apply_tag(tag, *buffer.get_bounds())
    width, height = round(pixels * 10), round(pixels * 3)
    stand(stage, view, width, height)
    layout = view.create_pango_layout(text)
    font = layout.get_context().get_font_description().copy()
    font.set_size(size)
    font.set_family("Adwaita Sans")
    layout.set_font_description(font)
    return {"size": size / Pango.SCALE, "baseline": layout.get_baseline() / Pango.SCALE, "place": place(view, 0),
            "picture": eye.shot(view, width, height).packed()}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("out")
    parser.add_argument("--scale", type=int, default=1)
    parser.add_argument("--theme", default="libadwaita")
    options = parser.parse_args()
    asked = os.environ.get("GSK_RENDERER", "default")
    Gtk.init()
    stage = Stage(options.theme)
    stage.scheme(False)
    renderer = stage.window.get_renderer()
    eye = Scaled(WindowEye(stage.window), options.scale)
    found = {"gtk": [Gtk.get_major_version(), Gtk.get_minor_version(), Gtk.get_micro_version()], "pango": Pango.version_string(),
             "scale": options.scale, "asked": asked, "renderer": type(renderer).__name__, "display": type(Gdk.Display.get_default()).__name__,
             "fonts": fonts(stage.window), "cases": {}}
    for text in TEXTS:
        for pixels in SIZES:
            found["cases"][f"{text}/{pixels}"] = measure(stage, eye, text, pixels)
            stage.clear()
    os.makedirs(options.out, exist_ok=True)
    with open(os.path.join(options.out, f"baselines-{asked}-{options.scale}.json"), "w") as file:
        json.dump(found, file)
    print(f"baselines: asked {asked}, drawn by {found['renderer']} at scale {options.scale}: {len(found['cases'])} cases")


if __name__ == "__main__":
    main()
