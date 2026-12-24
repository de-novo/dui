"""Options of controls whose looks were written from the documentation, and controls that no
picture shows yet. Only the public GTK 4 API is used."""
from gi.repository import Gtk

from cases_buttons import dress
from cases_lists import LIST_ROWS, TABLE_ROWS, column_view, list_box
from cases_ranges import HALF
from spec import Spec, find, piece, text

WIDTH = 240
HALVES = (0.2, 0.4)


def with_setting(name, value, make):
    """The widget in an app that has this setting. The case needs a process of its own."""

    def made(states):
        Gtk.Settings.get_default().set_property(name, value)
        return make(states)

    return made


def inverted_scale(orientation, value=0.4, fill=None, marked=False, side=None):
    def made(states):
        widget = Gtk.Scale.new_with_range(orientation, 0, 1, 0.1)
        widget.set_value(value)
        widget.set_inverted(True)
        if fill is not None:
            widget.set_show_fill_level(True)
            widget.set_restrict_to_fill_level(False)
            widget.set_fill_level(fill)
        if marked:
            for place in (0, 0.5, 1):
                widget.add_mark(place, Gtk.PositionType.BOTTOM, None)
        if side is not None:
            widget.set_draw_value(True)
            widget.set_value_pos(side)
            widget.set_digits(1)
        return dress(widget, states)

    return made


def controls(layout, side=Gtk.PackType.END):
    return lambda states: dress(Gtk.WindowControls(side=side, decoration_layout=layout), states)


def titled(layout):
    def made(states):
        bar = Gtk.HeaderBar(show_title_buttons=True, decoration_layout=layout)
        bar.set_title_widget(Gtk.Label(label="Title", css_classes=["title"]))
        return dress(bar, states)

    return made


def combo(has_entry):
    def made(states):
        widget = Gtk.ComboBoxText.new_with_entry() if has_entry else Gtk.ComboBoxText()
        for name in ("One", "Two"):
            widget.append_text(name)
        widget.set_active(0)
        return dress(widget, states)

    return made


def lined_list(states):
    box = list_box(states)
    box.set_show_separators(True)
    return box


def lined_table(rows, columns):
    def made(states):
        view = column_view(states)
        view.set_show_row_separators(rows)
        view.set_show_column_separators(columns)
        return view

    return made


def panes(wide, orientation=Gtk.Orientation.HORIZONTAL):
    def made(states):
        sides = [Gtk.Label(label=name, hexpand=True, vexpand=True) for name in ("One", "Two")]
        widget = Gtk.Paned(orientation=orientation, wide_handle=wide, start_child=sides[0], end_child=sides[1])
        widget.set_position(60)
        return dress(widget, states)

    return made


def scrolled(has_frame):
    def made(states):
        box = Gtk.ScrolledWindow(has_frame=has_frame, hscrollbar_policy=Gtk.PolicyType.NEVER, vscrollbar_policy=Gtk.PolicyType.NEVER)
        box.set_child(Gtk.Label(label="Content"))
        return dress(box, states)

    return made


def text_cells(single):
    """A cell with a line break in its text."""

    def made(_states):
        store = Gtk.ListStore(str)
        store.append(["One\nTwo"])
        view = Gtk.TreeView(model=store, headers_visible=False)
        renderer = Gtk.CellRendererText(single_paragraph_mode=single)
        view.append_column(Gtk.TreeViewColumn(cell_renderer=renderer, text=0))
        view.get_selection().set_mode(Gtk.SelectionMode.NONE)
        return view

    return made


def message(_states):
    return Gtk.MessageDialog(message_type=Gtk.MessageType.QUESTION, text="Title", secondary_text="Text", buttons=Gtk.ButtonsType.OK_CANCEL)


def three_answers(_states):
    """Buttons in the order that `add_button` gets them."""
    dialog = Gtk.MessageDialog(message_type=Gtk.MessageType.QUESTION, text="Title", secondary_text="Text", buttons=Gtk.ButtonsType.NONE)
    for name, response in (("Cancel", Gtk.ResponseType.CANCEL), ("Apply", Gtk.ResponseType.APPLY), ("OK", Gtk.ResponseType.OK)):
        dialog.add_button(name, response)
    return dialog


def shortcut(kind, **more):
    return lambda states: dress(Gtk.ShortcutsShortcut(shortcut_type=kind, title="Title", **more), states)


def shortcuts_window(height):
    """Six groups of three keys, with a room of `height` for one column."""

    def made(_states):
        window = Gtk.ShortcutsWindow(default_width=900, default_height=600)
        section = Gtk.ShortcutsSection(section_name="keys", title="Keys", max_height=height, visible=True)
        for at in range(6):
            group = Gtk.ShortcutsGroup(title=f"Group {at + 1}")
            for key in "abc":
                group.add_shortcut(Gtk.ShortcutsShortcut(accelerator=f"<Control>{key}", title=f"Key {key}"))
            section.add_group(group)
        window.add_section(section)
        return window

    return made


def keys(name):
    """The row of one key as the look holds it. `word` names the key that has more than a letter."""
    return piece("keyboard-shortcuts-row", *(text(key, "keys") for key in ("Ctrl", name.upper())), text(f"Key {name}", "title"), numbers={"word": 0})


def key_columns(*columns):
    """A section whose groups stand in these columns, by their numbers."""
    groups = [[piece("keyboard-shortcuts-group", text(f"Group {at}", "title"), *(keys(name) for name in "abc")) for at in column] for column in columns]
    return [piece("keyboard-shortcuts-section", *(piece("keyboard-shortcuts-column", *column) for column in groups))]


HORIZONTAL, VERTICAL = Gtk.Orientation.HORIZONTAL, Gtk.Orientation.VERTICAL
TURNED = {**HALF, "inverted": 1}
ANSWERS = [piece("dialog-action", text(name, "label"), slot="actions") for name in ("Cancel", "OK")]
# Each gesture with the text that GTK wrote below the title.
GESTURES = {"pinch": (Gtk.ShortcutType.GESTURE_PINCH, "Two finger pinch"), "stretch": (Gtk.ShortcutType.GESTURE_STRETCH, "Two finger stretch"),
            "rotate-clockwise": (Gtk.ShortcutType.GESTURE_ROTATE_CLOCKWISE, "Rotate clockwise"),
            "two-finger-swipe-left": (Gtk.ShortcutType.GESTURE_TWO_FINGER_SWIPE_LEFT, "Two finger swipe left")}

OPTIONS = [
    # Ranges that grow from their other end.
    *[Spec("progress-bar", "Gtk.ProgressBar:inverted", lambda states, value=value: dress(Gtk.ProgressBar(fraction=value, inverted=True), states),
           name=f"inverted-{round(value * 100)}", numbers={**TURNED, "value": value}, width=WIDTH) for value in HALVES],
    *[Spec("gauge", "Gtk.LevelBar:inverted", lambda states, value=value: dress(Gtk.LevelBar(min_value=0, max_value=1, value=value, inverted=True), states),
           name=f"inverted-{round(value * 100)}", numbers={**TURNED, "value": value}, width=WIDTH) for value in HALVES],
    Spec("gauge", "Gtk.LevelBar:inverted", lambda states: dress(Gtk.LevelBar(mode=Gtk.LevelBarMode.DISCRETE, min_value=0, max_value=5, value=2, inverted=True), states),
         variant="discrete", name="inverted", numbers={"value": 2, "minimum": 0, "maximum": 5, "inverted": 1}, width=WIDTH),
    Spec("slider", "Gtk.Range:inverted", inverted_scale(HORIZONTAL), name="inverted", states=[(), ("disabled",)], numbers=TURNED, width=WIDTH),
    Spec("slider", "Gtk.Range:inverted, fill-level", inverted_scale(HORIZONTAL, fill=0.7), name="inverted-fill", numbers={**TURNED, "secondary": 0.7}, width=WIDTH),
    Spec("slider", "Gtk.Range:inverted, Gtk.Scale.add_mark", inverted_scale(HORIZONTAL, marked=True), name="inverted-marks",
         numbers={**TURNED, "mark-after-1": 0, "mark-after-2": 0.5, "mark-after-3": 1}, width=WIDTH),
    Spec("slider", "Gtk.Range:inverted, Gtk.Scale:value-pos", inverted_scale(HORIZONTAL, side=Gtk.PositionType.TOP), variant="value-top", name="inverted",
         numbers=TURNED, texts={"value": "0.4"}, width=WIDTH),
    Spec("slider", "Gtk.Range:inverted, orientation", inverted_scale(VERTICAL), variant="vertical", name="inverted", states=[(), ("disabled",)], numbers=TURNED, height=WIDTH),
    # The buttons of a window that a decoration layout keeps.
    Spec("window-controls", "Gtk.WindowControls:decoration-layout", controls(":close"), name="close", numbers={"without-minimize": 1, "without-maximize": 1}),
    Spec("window-controls", "Gtk.WindowControls:decoration-layout", controls(":minimize,close"), name="minimize-close", numbers={"without-maximize": 1}),
    Spec("window-controls", "Gtk.WindowControls:decoration-layout", controls("close:", Gtk.PackType.START), name="start-close", numbers={"without-minimize": 1, "without-maximize": 1}),
    Spec("title-bar", "Gtk.HeaderBar:decoration-layout", titled(":close"), name="close", texts={"heading": "Title"}, width=320,
         content=[piece("window-controls", numbers={"without-minimize": 1, "without-maximize": 1}, slot="trailing")]),
    # An entry and a button in one control.
    Spec("drop-down-list", "Gtk.ComboBox", combo(False), name="combo", states=[(), ("disabled",)], numbers={"cell": 1}, texts={"string": "One"}, width=WIDTH),
    Spec("drop-down-list", "Gtk.ComboBox:has-entry", combo(True), name="combo-entry", states=[(), ("hovered",), ("disabled",)], numbers={"entry": 1}, texts={"string": "One"}, width=WIDTH),
    # Shapes inside a switch.
    *[Spec("switch", "Gtk.Settings:gtk-show-status-shapes", with_setting("gtk-show-status-shapes", True, lambda states: dress(Gtk.Switch(active="checked" in states, state="checked" in states), states)),
           name="shapes", states=[(), ("checked",), ("disabled",), ("checked", "disabled")], numbers={"shapes": 1}, alone=True)],
    # The order of the buttons of a dialog.
    Spec("alert-dialog", "Gtk.Settings:gtk-alternative-button-order", with_setting("gtk-alternative-button-order", True, message), variant="question", name="other-order",
         stage="window", texts={"heading": "Title", "detail": "Text"}, content=ANSWERS, alone=True),
    *[Spec("alert-dialog", "Gtk.Dialog.add_button", with_setting("gtk-alternative-button-order", other, three_answers), variant="question",
           name="three-other-order" if other else "three", stage="window", texts={"heading": "Title", "detail": "Text"},
           content=[piece("dialog-action", text(name, "label"), slot="actions") for name in ("Cancel", "Apply", "OK")], alone=True) for other in (False, True)],
    # The sign that stands for a line break.
    *[Spec("tree", "Gtk.CellRendererText:single-paragraph-mode", text_cells(single), name="one-paragraph" if single else "two-paragraphs",
           content=[piece("tree-item", text("One\u21b5Two" if single else "One\nTwo", "cells"), numbers={"flat": 1})], width=WIDTH, height=60) for single in (False, True)],
    # A password whose eye the app shows or not, and whose last sign the setting leaves readable.
    Spec("password-field", "Gtk.PasswordEntry:show-peek-icon", lambda states: dress(Gtk.PasswordEntry(text="abc", show_peek_icon=False), states), name="without-eye",
         texts={"string": "●●●"}, width=WIDTH),
    Spec("password-field", "Gtk.Settings:gtk-entry-password-hint-timeout",
         with_setting("gtk-entry-password-hint-timeout", 60000, lambda states: dress(Gtk.PasswordEntry(text="abc"), states)), name="hint",
         texts={"string": "●●●"}, width=WIDTH, alone=True),
    # Fields and panes without or with a frame.
    Spec("text-field", "Gtk.Entry:has-frame", lambda states: dress(Gtk.Entry(text="Text", has_frame=False), states), name="without-frame",
         states=[(), ("focused",), ("disabled",)], numbers={"without-frame": 1}, texts={"string": "Text"}, width=WIDTH),
    *[Spec("scroll-view", "Gtk.ScrolledWindow:has-frame", scrolled(framed), name="framed" if framed else "plain", texts={"content": "Content"},
           width=WIDTH, height=60) for framed in (False, True)],
    # Lines between the rows and the columns.
    Spec("list", "Gtk.ListBox:show-separators", lined_list, name="lines", numbers={"lines": 1}, content=LIST_ROWS, width=WIDTH, height=120),
    *[Spec("table", "Gtk.ColumnView:show-row-separators, show-column-separators", lined_table(rows, columns), name=name,
           numbers={key: 1 for key, given in (("row-lines", rows), ("column-lines", columns)) if given}, content=TABLE_ROWS, width=WIDTH, height=120)
      for name, rows, columns in (("lines-rows", True, False), ("lines-columns", False, True), ("lines-both", True, True))],
    # The line between two panes.
    *[Spec("pane-divider", "Gtk.Paned:wide-handle", panes(wide, orientation), name=("wide" if wide else "thin") + ("" if orientation == HORIZONTAL else "-vertical"),
           width=WIDTH, height=160, subject=find("separator"), numbers={"wide": 1} if wide else None, **({} if orientation == VERTICAL else {"variant": "vertical"})) for wide in (False, True) for orientation in (HORIZONTAL, VERTICAL)],
    # The picture of a gesture, and groups over the columns of a page of keys.
    *[Spec("keyboard-shortcuts-row", "Gtk.ShortcutsShortcut:shortcut-type", shortcut(kind), variant=name, numbers={"gesture": 1}, texts={"title": "Title", "subtitle": says}, width=WIDTH) for name, (kind, says) in GESTURES.items()],
    *[Spec("keyboard-shortcuts-window", "Gtk.ShortcutsSection:max-height", shortcuts_window(height), name=f"height-{height}", stage="window",
           numbers={"solid": 1}, content=content, width=900, height=600)
      for height, content in ((6, [*key_columns([4], [6]), *(text(str(at), "pages") for at in (1, 2, 3))]), (12, key_columns([1, 2, 3], [4, 5, 6])))],
]
