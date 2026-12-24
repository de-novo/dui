"""Sliders, bars and rings that show a number."""
from gi.repository import Gtk

from cases_buttons import dress
from spec import Spec, text

WIDTH = 200
MOVABLE = [(), ("hovered",), ("pressed",), ("focused",), ("disabled",)]
ENDS = {"empty": 0, "full": 1}
WORDS = ("Low", "Middle", "High")
HALF = {"value": 0.4, "minimum": 0, "maximum": 1}


def scale(states, fill=None, marks=(), digits=None, side=None, value=0.4):
    widget = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 0, 1, 0.1)
    widget.set_value(value)
    if fill is not None:
        widget.set_show_fill_level(True)
        widget.set_restrict_to_fill_level(False)
        widget.set_fill_level(fill)
    for place, position, label in marks:
        widget.add_mark(place, position, label)
    if side is not None:
        widget.set_draw_value(True)
        widget.set_value_pos(side)
    if digits is not None:
        widget.set_digits(digits)
    return dress(widget, states)


def with_value(side, digits=1, value=0.4):
    shown = f"{value:.{digits}f}"
    name = side.value_nick
    return Spec("slider", "Gtk.Scale:value-pos, digits", lambda states: scale(states, digits=digits, side=side, value=value),
                name=f"value-{name}-{digits}{'' if value == 0.4 else f'-at-{value}'}", numbers={**HALF, "value": value}, texts={"value": shown},
                variant=f"value-{name}", width=WIDTH)


def with_marks(name, *positions, labels=(), states=((),), value=0.4):
    """Marks at both ends and in the middle, on each of the sides. In the model the numbers
    `mark-before-1`, `mark-before-2` and so on lie above the trough, those of `mark-after` below
    it, and a slot of the same name holds the text of a mark."""
    places = (0, 0.5, 1)
    sides = {position: "mark-before" if position == Gtk.PositionType.TOP else "mark-after" for position in positions}
    marks = [(value, position, labels[at] if labels else None) for position in positions for at, value in enumerate(places)]
    numbers = {f"{side}-{at}": value for side in sides.values() for at, value in enumerate(places, 1)}
    content = [text(label, f"{side}-{at}") for side in sides.values() for at, label in enumerate(labels, 1)]
    return Spec("slider", "Gtk.Scale.add_mark", lambda given: scale(given, marks=marks, value=value), name=name, states=list(states), width=WIDTH,
                numbers={**HALF, "value": value, **numbers}, content=content or None)


def vertical(states, value=0.4):
    widget = Gtk.Scale.new_with_range(Gtk.Orientation.VERTICAL, 0, 1, 0.1)
    widget.set_value(value)
    return dress(widget, states)


def bar(states, label=None):
    widget = Gtk.ProgressBar(fraction=0.4, show_text=label is not None)
    if label:
        widget.set_text(label)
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
    # The knob at both ends of the trough.
    *[Spec("slider", "Gtk.Range:adjustment", lambda states, value=value: scale(states, value=value), name=name, numbers={**HALF, "value": value}, width=WIDTH)
      for name, value in ENDS.items()],
    *[with_value(Gtk.PositionType.TOP, value=value) for value in ENDS.values()],
    with_marks("marks", Gtk.PositionType.BOTTOM, states=[(), ("hovered",), ("focused",), ("disabled",)]),
    # The pointed knob in the middle of the trough, which lies on a whole point.
    with_marks("marks-middle", Gtk.PositionType.BOTTOM, states=[(), ("focused",), ("disabled",)], value=0.5),
    with_marks("marks-labels", Gtk.PositionType.BOTTOM, labels=WORDS),
    with_marks("marks-before", Gtk.PositionType.TOP, states=[(), ("focused",), ("disabled",)]),
    with_marks("marks-before-labels", Gtk.PositionType.TOP, labels=WORDS),
    with_marks("marks-both", Gtk.PositionType.TOP, Gtk.PositionType.BOTTOM),
    *[with_value(side) for side in SIDES],
    with_value(Gtk.PositionType.TOP, 3),
    Spec("slider", "Gtk.Scale:orientation", vertical, variant="vertical", numbers=HALF, height=WIDTH),
    *[Spec("slider", "Gtk.Scale:orientation", lambda states, value=value: vertical(states, value), variant="vertical", name=name, numbers={**HALF, "value": value}, height=WIDTH)
      for name, value in ENDS.items()],
    Spec("progress-bar", "Gtk.ProgressBar", bar, states=[(), ("disabled",)], numbers=HALF, width=WIDTH),
    Spec("progress-bar", "Gtk.ProgressBar:text", lambda states: bar(states, "40 %"), name="text", numbers=HALF,
         texts={"string": "40 %"}, width=WIDTH),
    *[Spec("gauge", "Gtk.LevelBar", lambda states, value=value: level(states, value), name=str(round(value * 100)),
           numbers={**HALF, "value": value}, width=WIDTH) for value in (0.2, 0.6, 1)],
    Spec("gauge", "Gtk.LevelBar:mode", lambda states: level(states, 3, Gtk.LevelBarMode.DISCRETE, 5), variant="discrete",
         numbers={"value": 3, "minimum": 0, "maximum": 5}, width=WIDTH),
    # Blocks whose whole points leave more of the width over.
    *[Spec("gauge", "Gtk.LevelBar:mode", lambda states, most=most: level(states, 2, Gtk.LevelBarMode.DISCRETE, most), variant="discrete", name=f"of-{most}",
           numbers={"value": 2, "minimum": 0, "maximum": most}, width=WIDTH) for most in (3, 7)],
    Spec("progress-ring", "Gtk.Spinner", lambda states: dress(Gtk.Spinner(spinning=True), states),
         limit="the spinner turns, and a picture shows one moment"),
    Spec("scrollbar", "Gtk.Scrollbar", scrollbar, states=[(), ("hovered",)], numbers={"extent": 0.4}, height=WIDTH),
]
