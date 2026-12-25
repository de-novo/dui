"""One case of the GTK reference host: a widget, the states it is drawn in and what the app
put into it. Only the public GTK 4 API is used."""
from dataclasses import dataclass, field
from typing import Callable, Optional

from gi.repository import Gtk

FLAGS = Gtk.StateFlags
# The states a pointer or the keyboard gives a widget. The others (disabled, checked,
# selected, mixed, expanded, error) are properties, which a case sets on its own widget.
INPUT_STATES = {
    "hovered": FLAGS.PRELIGHT,
    "pressed": FLAGS.PRELIGHT | FLAGS.ACTIVE,
    "focused": FLAGS.FOCUSED | FLAGS.FOCUS_VISIBLE | FLAGS.FOCUS_WITHIN,
}


@dataclass
class Spec:
    kind: str
    source: str
    # Makes the widget with the states that are properties.
    make: Callable[[frozenset], Gtk.Widget]
    variant: Optional[str] = None
    # A name that tells apart two cases of one kind and variant.
    name: Optional[str] = None
    states: list = field(default_factory=lambda: [()])
    numbers: Optional[dict] = None
    texts: Optional[dict] = None
    content: Optional[list] = None
    # Keywords of the model that the app's own arguments stand for, by style property.
    style: Optional[dict] = None
    width: Optional[int] = None
    height: Optional[int] = None
    # `inline` stands in the window, `popover` opens over it, `window` is one of its own.
    stage: str = "inline"
    # The widget inside the made one that takes the pointer or the keyboard.
    target: Callable[[Gtk.Widget], Gtk.Widget] = lambda widget: widget
    # The widget inside the made one that the control's look describes.
    subject: Callable[[Gtk.Widget], Gtk.Widget] = lambda widget: widget
    # Shows what the made widget opens over itself, and gives the widget of that surface. The
    # picture is of that one, and `subject` looks inside it.
    opens: Optional[Callable[[Gtk.Widget], Gtk.Widget]] = None
    # Whether each picture needs a process of its own, because the widget keeps what another
    # one of its class was given.
    alone: bool = False
    # Why one picture cannot stand for the control, when it cannot.
    limit: Optional[str] = None

    def case_id(self, states):
        return "-".join([self.kind, *filter(None, [self.variant, self.name]), *states])


def text(value, slot=None):
    return {"text": value, **({"slot": slot} if slot else {})}


def piece(kind, *content, **more):
    """A control inside the control, for the comparison to build: `slot`, `states`,
    `variant` and `numbers` as in a case,
    and `given` for the size the app gives it."""
    return {"kind": kind, **more, "content": list(content)}


def apply_input(widget, states):
    """Gives a mapped widget the pointer and keyboard states, on itself and on every widget
    from it up to the window, as a pointer over it does for hover."""
    for state in states:
        flags = INPUT_STATES.get(state)
        if flags is None:
            continue
        widget.set_state_flags(flags, False)
        if state == "focused":
            continue
        above = widget.get_parent()
        while above is not None and not isinstance(above, Gtk.Window):
            above.set_state_flags(FLAGS.PRELIGHT, False)
            above = above.get_parent()


def descendants(widget):
    """The widget and everything inside it, depth first."""
    yield widget
    child = widget.get_first_child()
    while child is not None:
        yield from descendants(child)
        child = child.get_next_sibling()


def find(name, nth=0):
    """Selects the nth descendant with a CSS name that GTK's class documentation gives."""

    def select(widget):
        found = [one for one in descendants(widget) if one.get_css_name() == name]
        return found[nth]

    return select
