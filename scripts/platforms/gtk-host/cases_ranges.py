"""Sliders, bars and rings that show a number."""
from gi.repository import Gtk

from cases_buttons import dress
from spec import Spec

WIDTH = 200
MOVABLE = [(), ("hovered",), ("pressed",), ("focused",), ("disabled",)]
HALF = {"value": 0.4, "minimum": 0, "maximum": 1}


def scale(states, fill=None, marks=(), digits=None, side=None):
    widget = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 0, 1, 0.1)
    widget.set_value(0.4)
    if fill is not None:
        widget.set_show_fill_level(True)
        widget.set_restrict_to_fill_level(False)
        widget.set_fill_level(fill)
    for value, position, label in marks:
        widget.add_mark(value, position, label)
    if side is not None:
        widget.set_draw_value(True)
        widget.set_value_pos(side)
    if digits is not None:
        widget.set_digits(digits)
    return dress(widget, states)


def with_value(side, digits=1):
    text = f"{0.4:.{digits}f}"
    name = side.value_nick
    return Spec("slider", "Gtk.Scale:value-pos, digits", lambda states: scale(states, digits=digits, side=side),
                name=f"value-{name}-{digits}", numbers=HALF, texts={"value": text}, variant=f"value-{name}", width=WIDTH)


def with_marks(name, position, labels=(None, None, None)):
    """Marks at both ends and in the middle, `before` the trough or `after` it."""
    side = "before" if position == Gtk.PositionType.TOP else "after"
    marks = [{"value": value, "side": side, **({"label": label} if label else {})} for value, label in zip((0, 0.5, 1), labels)]
    return Spec("slider", "Gtk.Scale.add_mark", lambda states: scale(states, marks=[(one["value"], position, one.get("label")) for one in marks]),
                name=name, numbers=HALF, marks=marks, width=WIDTH)


def vertical(states):
    widget = Gtk.Scale.new_with_range(Gtk.Orientation.VERTICAL, 0, 1, 0.1)
    widget.set_value(0.4)
    return dress(widget, states)


def bar(states, text=None):
    widget = Gtk.ProgressBar(fraction=0.4, show_text=text is not None)
    if text:
        widget.set_text(text)
    return dress(widget, states)


def level(states, value, mode=Gtk.LevelBarMode.CONTINUOUS, most=1):
    return dress(Gtk.LevelBar(mode=mode, min_value=0, max_value=most, value=value), states)


def scrollbar(states):
    adjustment = Gtk.Adjustment(lower=0, upper=100, page_size=40, value=0)
    return dress(Gtk.Scrollbar(orientation=Gtk.Orientation.VERTICAL, adjustment=adjustment), states)


SIDES = (Gtk.PositionType.TOP, Gtk.PositionType.BOTTOM, Gtk.PositionType.LEFT, Gtk.PositionType.RIGHT)

RANGES = [
    Spec("slider", "Gtk.Scale", scale, states=MOVABLE, numbers=HALF, width=WIDTH),
    Spec("slider", "Gtk.Range:fill-level", lambda states: scale(states, fill=0.7), name="fill", states=[(), ("disabled",)],
         numbers={**HALF, "secondary": 0.7}, width=WIDTH),
    with_marks("marks", Gtk.PositionType.BOTTOM),
    with_marks("marks-labels", Gtk.PositionType.BOTTOM, ("Low", "Middle", "High")),
    with_marks("marks-before", Gtk.PositionType.TOP),
    with_marks("marks-before-labels", Gtk.PositionType.TOP, ("Low", "Middle", "High")),
    *[with_value(side) for side in SIDES],
    with_value(Gtk.PositionType.TOP, 3),
    Spec("slider", "Gtk.Scale:orientation", vertical, variant="vertical", numbers=HALF, height=WIDTH),
    Spec("progress-bar", "Gtk.ProgressBar", bar, states=[(), ("disabled",)], numbers=HALF, width=WIDTH),
    Spec("progress-bar", "Gtk.ProgressBar:text", lambda states: bar(states, "40 %"), name="text", numbers=HALF,
         texts={"string": "40 %"}, width=WIDTH),
    *[Spec("gauge", "Gtk.LevelBar", lambda states, value=value: level(states, value), name=str(round(value * 100)),
           numbers={**HALF, "value": value}, width=WIDTH) for value in (0.2, 0.6, 1)],
    Spec("gauge", "Gtk.LevelBar:mode", lambda states: level(states, 3, Gtk.LevelBarMode.DISCRETE, 5), variant="discrete",
         numbers={"value": 3, "minimum": 0, "maximum": 5}, width=WIDTH),
    Spec("progress-ring", "Gtk.Spinner", lambda states: dress(Gtk.Spinner(spinning=True), states),
         limit="the spinner turns, and a picture shows one moment"),
    Spec("scrollbar", "Gtk.Scrollbar", scrollbar, states=[(), ("hovered",)], numbers={"extent": 0.4}, height=WIDTH),
]
