"""Fields that take text."""
from gi.repository import Gtk

from cases_buttons import dress
from icons import BLOCK, SIZE
from spec import Spec

EDITABLE = [(), ("hovered",), ("focused",), ("disabled",), ("error",), ("error", "focused")]
PLAIN = [(), ("focused",), ("disabled",)]
WIDTH = 200


def field(make):
    return lambda states: dress(make(), states, ["error"] if "error" in states else ())


def text_view(states):
    view = Gtk.TextView()
    view.get_buffer().set_text("Text")
    return dress(view, states)


def progress_entry():
    return Gtk.Entry(text="Text", progress_fraction=0.4)


def icon_entry():
    return Gtk.Entry(text="Text", primary_icon_name=BLOCK, secondary_icon_name=BLOCK)


ICONS = [{"block": SIZE, "slot": "leading-icon"}, {"block": SIZE, "slot": "trailing-icon"}]

FIELDS = [
    Spec("text-field", "Gtk.Entry", field(lambda: Gtk.Entry(text="Text")), states=EDITABLE, texts={"string": "Text"}, width=WIDTH),
    Spec("text-field", "Gtk.Entry:placeholder-text", field(lambda: Gtk.Entry(placeholder_text="Hint")), name="placeholder",
         states=[(), ("disabled",)], texts={"placeholder": "Hint"}, width=WIDTH),
    Spec("text-field", "Gtk.Entry:progress-fraction", field(progress_entry), name="progress", states=PLAIN,
         texts={"string": "Text"}, numbers={"progress": 0.4}, width=WIDTH),
    Spec("text-field", "Gtk.Entry:primary-icon-name", field(icon_entry), name="icons", states=[(), ("disabled",)],
         texts={"string": "Text"}, content=ICONS, width=WIDTH),
    Spec("password-field", "Gtk.PasswordEntry", field(lambda: Gtk.PasswordEntry(text="abc", show_peek_icon=True)), states=PLAIN,
         texts={"string": "●●●"}, width=WIDTH),
    Spec("search-field", "Gtk.SearchEntry", field(lambda: Gtk.SearchEntry(text="Text")), states=PLAIN,
         texts={"string": "Text"}, width=WIDTH),
    Spec("search-field", "Gtk.SearchEntry:placeholder-text", field(lambda: Gtk.SearchEntry(placeholder_text="Search")),
         name="placeholder", texts={"placeholder": "Search"}, width=WIDTH),
    Spec("number-field", "Gtk.SpinButton", field(lambda: Gtk.SpinButton.new_with_range(0, 100, 1)), states=PLAIN, texts={"string": "0"},
         numbers={"value": 0, "minimum": 0, "maximum": 100}),
    Spec("text-area", "Gtk.TextView", text_view, states=[(), ("disabled",)], texts={"string": "Text"}, width=WIDTH, height=60),
]
