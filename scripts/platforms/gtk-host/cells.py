"""Where a tree view writes in its cells, and where the lines of the color editor lie.

Both have no widgets of their own there. The first follows from the public answers of the view
and its cell renderer, the second from a picture of the plane.
"""
from gi.repository import Gtk, Pango

import facts
from cases_lists import tree
from cases_panes import color_chooser
from lettering import Shot, stand
from spec import descendants

WIDTH = 240
# Colors at the edges of the plane: full brightness, none, and full brightness without a hue.
EDGES = {"bright": "#ff8080", "pure": "#ff0000", "black": "#000000", "white": "#ffffff"}


def text_in(view, column, path, cell):
    """The text of one cell, its place in the view and its baseline."""
    renderer = column.get_cells()[0]
    column.cell_set_cell_data(view.get_model(), view.get_model().get_iter(path), False, False)
    area = renderer.get_aligned_area(view, Gtk.CellRendererState(0), cell)
    layout = view.create_pango_layout(renderer.get_property("text"))
    _, logical = layout.get_pixel_extents()
    pad = renderer.get_padding()
    x, y = view.convert_bin_window_to_widget_coords(area.x, area.y)
    return {"text": layout.get_text(), "area": facts.box(x, y, area.width, area.height), "padding": list(pad),
            "layout": [logical.width, logical.height], "baseline": facts.number(layout.get_baseline() / Pango.SCALE)}


def cells(stage, _eye, expander):
    view = tree(expander=expander)
    stand(stage, view, WIDTH, -1)
    found = []
    for path in (Gtk.TreePath.new_from_string("0"), Gtk.TreePath.new_from_string("0:0")):
        for column in view.get_columns():
            cell = view.get_cell_area(path, column)
            found.append({"row": path.to_string(), "column": column.get_title(), "cell": facts.box(cell.x, cell.y, cell.width, cell.height), **text_in(view, column, path, cell)})
    return {"cells": found}


def crossing(stage, eye, color):
    chooser = color_chooser(color, True)
    stand(stage, chooser, -1, -1)
    plane = next(one for one in descendants(chooser) if one.get_css_name() == "plane")
    return {"picture": Shot(eye, plane, plane.get_width(), plane.get_height()).packed()}


def cases():
    """Name and arguments of each question."""
    for expander in (0, 1):
        yield f"cells/{expander}", cells, (expander,)
    for name, color in EDGES.items():
        yield f"crossing/{name}", crossing, (color,)
