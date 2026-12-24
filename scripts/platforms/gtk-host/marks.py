"""Measures the marks that GTK shows for characters without ink (`TextTag.show-spaces`).

    marks.py OUT --scale 1|2 [--theme libadwaita|gtk]

Writes OUT/marks-N.json in the form of boxes.py: for each case what the public API tells about the
runs, in points, the glyphs of each run where the binding gives them, and the pixels of the text.
"""
import argparse
import json
import os

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Pango  # noqa: E402

from boxes import POINTS, Scaled, fonts, points  # noqa: E402
from host import Stage  # noqa: E402
from lettering import place, rgba, stand  # noqa: E402
from motion import Eye  # noqa: E402

FLAGS = Pango.ShowFlags
SHOWN = {"spaces": FLAGS.SPACES, "line-breaks": FLAGS.LINE_BREAKS, "ignorables": FLAGS.IGNORABLES,
         "all": FLAGS.SPACES | FLAGS.LINE_BREAKS | FLAGS.IGNORABLES}
BLANKS = ("0020", "0009", "00a0", "2003", "2028")
IGNORED = ("200b", "200c", "200d", "2060", "feff", "00ad", "200e", "202a")
# The ends of a paragraph.
ENDS = ("000a", "2029")
SIZES = (11, 13, 18, 24, 48)
FAMILIES = ("Sans", "Monospace")
FAMILY_SIZE = 18


def glyphs(run):
    """The number and the width of each glyph, or None where the binding does not give them."""
    try:
        return [{"glyph": one.glyph, "width": one.geometry.width / Pango.SCALE} for one in run.glyphs.glyphs]
    except (AttributeError, TypeError):
        return None


def runs(layout):
    found, here = [], layout.get_iter()
    while True:
        run = here.get_run_readonly()
        if run is not None:
            ink, logical = here.get_run_extents()
            found.append({"at": here.get_index(), "ink": points(ink), "logical": points(logical), "glyphs": glyphs(run),
                          "font": run.item.analysis.font.describe().to_string()})
        if not here.next_run():
            return found


def laid_out(view, text, size, family, flags):
    layout = view.create_pango_layout(text)
    font = layout.get_context().get_font_description().copy()
    font.set_size(size)
    font.set_family(family)
    layout.set_font_description(font)
    attributes = Pango.AttrList()
    attributes.insert(Pango.attr_show_new(flags))
    layout.set_attributes(attributes)
    return {"baseline": layout.get_baseline() / Pango.SCALE, "runs": runs(layout)}


def measure(stage, eye, code, shown, pixels, family):
    text, size = f"a{chr(int(code, 16))}b", round(pixels * POINTS * Pango.SCALE)
    view = Gtk.TextView(editable=False, cursor_visible=False)
    buffer = view.get_buffer()
    buffer.set_text(text)
    tag = buffer.create_tag("one", size=size, family=family, show_spaces=SHOWN[shown], foreground_rgba=rgba("#000000"))
    buffer.apply_tag(tag, *buffer.get_bounds())
    width, height = max(80, round(pixels * 6)), max(60, round(pixels * 4))
    stand(stage, view, width, height)
    try:
        layout = laid_out(view, text, size, family, SHOWN[shown])
    except Exception as error:  # noqa: BLE001 - the picture is worth keeping without it
        layout = {"error": f"{type(error).__name__}: {error}"}
    return {"size": size / Pango.SCALE, "places": [place(view, at) for at in range(len(text))],
            "layout": layout, "picture": eye.shot(view, width, height).packed()}


def cases():
    """Name and arguments of each case."""
    faces = [*((pixels, "Adwaita Sans") for pixels in SIZES), *((FAMILY_SIZE, family) for family in FAMILIES)]
    groups = ((BLANKS, ("spaces", "line-breaks", "all")), (IGNORED, ("ignorables",)), (ENDS, ("line-breaks", "all")))
    for codes, flags in groups:
        for code in codes:
            for shown in flags:
                for pixels, family in faces:
                    yield f"{code}/{shown}/{pixels}/{family}", (code, shown, pixels, family)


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
    found = {"gtk": [Gtk.get_major_version(), Gtk.get_minor_version(), Gtk.get_micro_version()], "pango": Pango.version_string(),
             "scale": options.scale, "fonts": fonts(stage.window), "cases": {}}
    failed = 0
    for name, given in cases():
        try:
            found["cases"][name] = measure(stage, eye, *given)
        except Exception as error:  # noqa: BLE001 - one case must not end the others
            found["cases"][name] = {"error": f"{type(error).__name__}: {error}"}
            failed += 1
            print("marks:", name, found["cases"][name]["error"])
        finally:
            stage.clear()
    with open(os.path.join(options.out, f"marks-{options.scale}.json"), "w") as file:
        json.dump(found, file)
    plain.renderer.unrealize()
    print(f"marks at scale {options.scale}: {len(found['cases'])} cases, {failed} failed")


if __name__ == "__main__":
    main()
