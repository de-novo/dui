"""Where GTK puts children that share a baseline, as its public API answers.

Each case is a row with one label and one container beside it, or a row that is higher than its
labels need. The properties under test are `baseline-child`, `baseline-row` and
`baseline-position`, on the widgets and on their layout managers.
"""
from gi.repository import Gtk, Pango

import facts
from capture import settle

SIZES = (10, 24, 16)
HIGH = 100
POSITIONS = {"top": Gtk.BaselinePosition.TOP, "center": Gtk.BaselinePosition.CENTER, "bottom": Gtk.BaselinePosition.BOTTOM}
ALIGNMENTS = {"fill": Gtk.Align.BASELINE_FILL, "center": Gtk.Align.BASELINE_CENTER, "none": Gtk.Align.FILL}


def label(text, size, align=None):
    """A label in the named font of the stage at `size` points."""
    widget = Gtk.Label(label=text, xalign=0)
    attributes = Pango.AttrList()
    attributes.insert(Pango.attr_size_new(size * Pango.SCALE))
    widget.set_attributes(attributes)
    if align is not None:
        widget.set_valign(align)
    return widget


class Room(Gtk.Widget):
    """A widget of no kind, which leaves the places of its children to a layout manager."""

    def __init__(self, manager, children):
        super().__init__()
        self.set_layout_manager(manager)
        for child in children:
            child.set_parent(self)

    def empty(self):
        while self.get_first_child() is not None:
            self.get_first_child().unparent()


def placed(widget, inside):
    """The border box of a widget and its baseline, from the top of `inside`."""
    frame = facts.bounds(widget, inside)
    own = widget.get_baseline()
    found = {"frame": frame, "baseline": None if own < 0 else facts.number(frame["y"] + own)}
    if isinstance(widget, Gtk.Label):
        found.update(text=widget.get_text(), textBaseline=facts.label(widget, inside)["baseline"])
    return found


def column_of(kind, number):
    """Three labels below each other, whose `number`th gives the baseline of all."""
    children = [label(f"x{size}", size) for size in SIZES]
    if kind == "Box":
        widget = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        for child in children:
            widget.append(child)
        if number is not None:
            widget.set_baseline_child(number)
        return widget, children
    if kind == "Grid":
        widget = Gtk.Grid()
        for row, child in enumerate(children):
            widget.attach(child, 0, row, 1, 1)
        if number is not None:
            widget.set_baseline_row(number)
        return widget, children
    manager = Gtk.BoxLayout(orientation=Gtk.Orientation.VERTICAL) if kind == "BoxLayout" else Gtk.GridLayout()
    widget = Room(manager, children)
    if kind == "BoxLayout" and number is not None:
        manager.set_baseline_child(number)
    if kind == "GridLayout":
        for row, child in enumerate(children):
            manager.get_layout_child(child).set_row(row)
        if number is not None:
            manager.set_baseline_row(number)
    return widget, children


def answer(stage, row, parts):
    """The places of `parts` in a row that stands on the stage."""
    row.set_halign(Gtk.Align.START)
    row.set_valign(Gtk.Align.START)
    stage.room.append(row)
    settle(stage.window)
    return {"row": placed(row, row), "parts": [placed(part, row) for part in parts]}


def beside(stage, kind, number, align, height=None):
    """A column of labels beside a label of another size, both on the baseline of the row."""
    column, children = column_of(kind, number)
    column.set_valign(align)
    row, alone = Gtk.Box(), label("x30", 30, align)
    row.append(alone)
    row.append(column)
    if height:
        row.set_size_request(-1, height)
    try:
        return answer(stage, row, [alone, column, *children])
    finally:
        if isinstance(column, Room):
            column.empty()


def row_of(kind, position, children):
    """A row of `children` that puts its baseline at `position` where it has room to spare."""
    if kind == "CenterBox":
        row = Gtk.CenterBox()
        for add, child in zip((row.set_start_widget, row.set_center_widget, row.set_end_widget), children):
            add(child)
    elif kind == "Box":
        row = Gtk.Box()
        for child in children:
            row.append(child)
    else:
        manager = Gtk.BoxLayout()
        if position is not None:
            manager.set_baseline_position(position)
        return Room(manager, children)
    if position is not None:
        row.set_baseline_position(position)
    return row


def spare(stage, kind, position, align, height):
    children = [label("x10", 10, align), label("x30", 30, align)]
    row = row_of(kind, position, children)
    if height:
        row.set_size_request(-1, height)
    try:
        return answer(stage, row, children)
    finally:
        if isinstance(row, Room):
            row.empty()


def cases():
    """Name and arguments of each question."""
    for kind in ("Box", "BoxLayout", "Grid", "GridLayout"):
        for number in (None, 0, 1, 2):
            for name, align in ALIGNMENTS.items():
                yield f"column/{kind}/{number}/{name}", beside, (kind, number, align)
        for number in (0, 2):
            yield f"column/{kind}/{number}/fill/high", beside, (kind, number, ALIGNMENTS["fill"], HIGH * 2)
    for kind in ("Box", "BoxLayout", "CenterBox"):
        for name, position in {"default": None, **POSITIONS}.items():
            for way in ("fill", "center"):
                yield f"row/{kind}/{name}/{way}", spare, (kind, position, ALIGNMENTS[way], HIGH)
            yield f"row/{kind}/{name}/fill/own", spare, (kind, position, ALIGNMENTS["fill"], None)
