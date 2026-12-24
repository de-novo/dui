"""Where a tree view writes in its cells, and where the lines of the color editor lie.

Both have no widgets of their own there. The first follows from the public answers of the view
and its cell renderer, the second from a picture of the plane.
"""
from gi.repository import Gtk, Pango

import cell_texts
import facts
from cases_lists import tree
from cases_panes import color_chooser
from lettering import Shot, stand
from spec import descendants

WIDTH = 240
# Colors at the edges of the plane: full brightness, none, and full brightness without a hue.
EDGES = {"bright": "#ff8080", "pure": "#ff0000", "black": "#000000", "white": "#ffffff"}


def text_in(view, column, path):
    """The text of one cell, its place in the view and its baseline."""
    layout, area, padding = cell_texts.place(view, column, column.get_cells()[0], path)
    _, logical = layout.get_pixel_extents()
    return {"text": layout.get_text(), "area": facts.box(*area), "padding": list(padding),
            "layout": [logical.width, logical.height], "baseline": facts.number(layout.get_baseline() / Pango.SCALE)}


def cells(stage, _eye, expander):
    view = tree(expander=expander)
    stand(stage, view, WIDTH, -1)
    found = []
    for path in (Gtk.TreePath.new_from_string("0"), Gtk.TreePath.new_from_string("0:0")):
        for column in view.get_columns():
            cell = view.get_cell_area(path, column)
            found.append({"row": path.to_string(), "column": column.get_title(), "cell": facts.box(cell.x, cell.y, cell.width, cell.height), **text_in(view, column, path)})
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
