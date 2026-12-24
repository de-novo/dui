"""What GTK shows for a while or in one state of its window: a tooltip, the list below a field,
a window without an edge, and the page of one of several sections of keys."""
import ctypes

from gi.repository import GLib, Graphene, Gtk

from cases_buttons import dress
from cases_dialogs import combo_cell
from cases_lists import WIDTH
from icons import BLOCK
from spec import Spec, descendants, find, piece, text

# How long a surface may take to appear, in microseconds.
PATIENCE = 3_000_000


def wait_for(found):
    """Runs the main loop until `found` gives something, and gives that."""
    context, limit = GLib.MainContext.default(), GLib.get_monotonic_time() + PATIENCE
    while GLib.get_monotonic_time() < limit:
        context.iteration(False)
        one = found()
        if one:
            return one
    raise RuntimeError("what the widget opens did not appear")


class Pointer:
    """The pointer of the X display, which only a tooltip asks for."""

    def __init__(self):
        self.x11 = ctypes.CDLL("libX11.so.6")
        self.x11.XOpenDisplay.restype = ctypes.c_void_p
        self.x11.XDefaultRootWindow.restype = ctypes.c_ulong
        self.display = ctypes.c_void_p(self.x11.XOpenDisplay(None))
        self.root = ctypes.c_ulong(self.x11.XDefaultRootWindow(self.display))

    def go(self, x, y):
        self.x11.XWarpPointer(self.display, 0, self.root, 0, 0, 0, 0, round(x), round(y))
        self.x11.XFlush(self.display)


def part(widget, name):
    """The mapped widget with this CSS name inside the made one, once it is there."""
    return wait_for(lambda: next((one for one in descendants(widget) if one.get_css_name() == name and one.get_mapped() and one.get_width() > 0), None))


def tip(words):
    return lambda states: dress(Gtk.Button(label="Text", tooltip_text=words), states)


def under_pointer(widget, along=0.5):
    """Rests the pointer on the widget, this part of its width from the left, until the window
    shows its tooltip."""
    window, pointer = widget.get_root(), Pointer()
    _, middle = widget.compute_point(window, Graphene.Point().init(widget.get_width() * along, widget.get_height() / 2))
    away = window.get_height() - 1
    steps = iter([(1, away), *((middle.x + at, middle.y) for at in range(3))])

    def move():
        at = next(steps, None)
        if at:
            pointer.go(*at)
        return at is not None

    GLib.timeout_add(100, move)
    return part(window, "tooltip")


def with_icon(_states):
    entry = Gtk.Entry(secondary_icon_name=BLOCK)
    entry.set_icon_tooltip_text(Gtk.EntryIconPosition.SECONDARY, "Tip")
    return entry


def names(*rows):
    store = Gtk.ListStore(str)
    for name in rows:
        store.append([name])
    return store


def field(_states):
    entry = Gtk.Entry()
    completion = Gtk.EntryCompletion(model=names("Alpha", "Beta", "Alps", "Metal"), popup_single_match=True)
    # The setter adds the cell that shows the text; the property alone does not.
    completion.set_text_column(0)
    entry.set_completion(completion)
    return entry


def typed(entry):
    """Types two letters, which begin two of the names and stand inside another."""
    entry.grab_focus()
    entry.get_delegate().emit("insert-at-cursor", "Al")
    return part(entry, "popover")


def box(_states):
    made = Gtk.ComboBox(model=names("One", "Two"))
    cells = Gtk.CellRendererText()
    made.pack_start(cells, True)
    made.add_attribute(cells, "text", 0)
    made.set_active(0)
    return made


def pulled(combo):
    combo.popup()
    return part(combo, "popover")


def pulled_cell(view):
    """The list of the combo box that edits the first cell."""
    return pulled(part(view, "combobox"))


def pointing(side):
    """A button with a popover on this side of it, whose arrow points at the button."""

    def made(states):
        button = dress(Gtk.Button(label="Text"), states)
        button.popover = Gtk.Popover(position=getattr(Gtk.PositionType, side.upper()), autohide=False, child=Gtk.Label(label="Content"))
        button.popover.set_parent(button)
        # GTK asks that the parent takes such a child away before it goes.
        button.connect("destroy", lambda one: one.popover.unparent())
        return button

    return made


def popped(button):
    button.popover.popup()
    return part(button, "popover")


def window(change=None):
    """A window with a header and a text, in the state that the method `change` asks for."""

    def made(_states):
        words = Gtk.Label(label="Text", halign=Gtk.Align.START, valign=Gtk.Align.START)
        one = Gtk.Window(title="Title", default_width=480, default_height=160, child=words)
        one.set_titlebar(Gtk.HeaderBar())
        if change:
            getattr(one, change)()
        return one

    return made


def sections(_states):
    """A window of keys with two pages, which the button in its header names."""
    made = Gtk.ShortcutsWindow(default_width=600, default_height=300)
    for title in ("One", "Two"):
        page = Gtk.ShortcutsSection(section_name=title.lower(), title=title, max_height=12, visible=True)
        group = Gtk.ShortcutsGroup(title="Group")
        group.add_shortcut(Gtk.ShortcutsShortcut(accelerator="<Control>a", title="Key a"))
        page.add_group(group)
        made.add_section(page)
    return made


LONG = "A tooltip whose words are so many that they do not stand in one line of it, because no line may be that long"


def bar(change):
    return piece("title-bar", text("Title", "title"), piece("window-controls", slot="trailing", **({"numbers": {"maximized": 1}} if change else {})), slot="title-bar")


FOUND = [piece("tree-item", text(name, "cells"), numbers={"flat": 1}) for name in ("Alpha", "Alps")]
ROWS = [piece("menu-item", text(name, "label"), states=["hovered"] if name == "One" else [], numbers={"cell": 1}) for name in ("One", "Two")]
KEYS = piece("keyboard-shortcuts-row", *(text(key, "keys") for key in ("Ctrl", "A")), text("Key a", "title"), numbers={"word": 0})
PAGE = piece("keyboard-shortcuts-section", piece("keyboard-shortcuts-column", piece("keyboard-shortcuts-group", text("Group", "title"), KEYS)))

SHOWN = [
    *[Spec("tooltip", "Gtk.Widget:tooltip-text", tip(words), name=name, content=[text(words)], opens=under_pointer, alone=True) for name, words in ((None, "Tip"), ("long", LONG))],
    # Whether a tooltip stands at the middle of its widget or at the pointer.
    Spec("tooltip", "Gtk.Widget:tooltip-text", tip("Tip"), name="wide", content=[text("Tip")], width=WIDTH, opens=lambda button: under_pointer(button, 0.25), alone=True),
    Spec("tooltip", "Gtk.Entry:secondary-icon-tooltip-text", with_icon, name="icon", content=[text("Tip")], width=WIDTH, opens=lambda entry: under_pointer(find("image")(entry)), alone=True),
    Spec("progress-ring", "Gtk.Spinner:spinning", lambda states: dress(Gtk.Spinner(spinning=False), states), name="off", states=[(), ("disabled",)], numbers={"off": 1}),
    Spec("menu", "Gtk.EntryCompletion", field, variant="completion", content=FOUND, width=WIDTH, opens=typed, subject=find("contents"), alone=True),
    Spec("menu", "Gtk.ComboBox.popup", box, variant="combo", content=ROWS, width=WIDTH, opens=pulled, subject=find("contents"), alone=True),
    Spec("menu", "Gtk.CellRendererCombo:model, text-column", combo_cell(False), variant="combo", name="cell", content=ROWS, width=WIDTH, height=80, opens=pulled_cell, subject=find("contents"), alone=True),
    *[Spec("popover", "Gtk.Popover:has-arrow", pointing(side), name=f"arrow-{side}", numbers={f"arrow-{side}": 1}, texts={"content": "Content"}, opens=popped, subject=find("contents"), alone=True)
      for side in ("top", "bottom", "left", "right")],
    *[Spec("window", source, window(change), name=name, stage="window", numbers={"solid": 1, **({name: 1} if change else {})}, content=[*([] if name == "fullscreen" else [bar(change)]), text("Text")], alone=True)
      for name, change, source in (("plain", None, "Gtk.Window"), ("maximized", "maximize", "Gtk.Window:maximized"), ("fullscreen", "fullscreen", "Gtk.Window:fullscreened"))],
    Spec("keyboard-shortcuts-window", "Gtk.ShortcutsSection:title", sections, name="sections", stage="window", numbers={"solid": 1}, content=[text("One", "section"), PAGE], alone=True),
]
