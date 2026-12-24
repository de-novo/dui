"""Pages of dialogs, cells that draw themselves and buttons that ask for a permission. Only the
public GTK 4 API is used, and the applications are entries that the host writes itself."""
import os

from gi.repository import GdkPixbuf, Gio, GLib, Gtk

from cases_buttons import dress
from icons import BLOCK
from spec import Spec, descendants, piece, text

WIDTH = 240
CREDITS = {"authors": ["Ada One", "Bo Two <bo@example.org>"], "documenters": ["Cy Three"], "artists": ["Di Four"], "translator_credits": "Ed Five"}
# How GTK writes the names of licenses. Releases of it differ in those and in the modes that they
# know.
NAMES = {
    "MIT_X11": "The MIT License (MIT)", "BSD": "BSD 2-Clause License", "BSD_3": "BSD 3-Clause License", "APACHE_2_0": "Apache License, Version 2.0",
    "MPL_2_0": "Mozilla Public License 2.0", "ARTISTIC": "Artistic License 2.0", "GPL_2_0": "GNU General Public License, version 2 or later",
    "GPL_2_0_ONLY": "GNU General Public License, version 2 only", "GPL_3_0": "GNU General Public License, version 3 or later",
    "GPL_3_0_ONLY": "GNU General Public License, version 3 only", "LGPL_2_1": "GNU Lesser General Public License, version 2.1 or later",
    "LGPL_2_1_ONLY": "GNU Lesser General Public License, version 2.1 only", "LGPL_3_0": "GNU Lesser General Public License, version 3 or later",
    "LGPL_3_0_ONLY": "GNU Lesser General Public License, version 3 only", "AGPL_3_0": "GNU Affero General Public License, version 3 or later",
    "AGPL_3_0_ONLY": "GNU Affero General Public License, version 3 only",
}
MODES = ("GTK", "OTHER", "MODIFIER_TAP")


def known(enum, names):
    """The members of `enum` among `names`, by their names in small letters."""
    return {name.lower().replace("_", "-"): getattr(enum, name) for name in names if hasattr(enum, name)}


def about(page, **given):
    """The dialog with the page of this title shown, as a press on its button does, or its first."""

    def made(_states):
        dialog = Gtk.AboutDialog(program_name="App", version="1.0", comments="Text", **given)
        if page is None:
            return dialog
        titles = []
        for stack in (one for one in descendants(dialog) if isinstance(one, Gtk.Stack)):
            pages = stack.get_pages()
            for at in range(pages.get_n_items()):
                titles.append((pages.get_item(at).get_title() or "").replace("_", ""))
                if titles[-1] == page:
                    stack.set_visible_child(pages.get_item(at).get_child())
                    return dialog
        raise RuntimeError(f"no page {page} among {titles}")

    return made


class Permission(Gio.Permission):
    """A permission that is held or not, and that can be asked for and given back."""

    def __init__(self, allowed, can_acquire, can_release):
        super().__init__()
        self.impl_update(allowed, can_acquire, can_release)


def lock(allowed, can_acquire, can_release, **words):
    return lambda states: dress(Gtk.LockButton(permission=Permission(allowed, can_acquire, can_release), **words), states)


def cell(renderer, name, kind, *values, before=None, **given):
    """A tree view of one column, with a cell of `renderer` for each value of its property `name`."""

    def made(_states):
        store = Gtk.ListStore(kind)
        for value in values:
            store.append([value])
        view = Gtk.TreeView(model=store, headers_visible=False)
        cells = renderer(**given)
        column = Gtk.TreeViewColumn(cell_renderer=cells)
        column.add_attribute(cells, name, 0)
        view.append_column(column)
        view.get_selection().set_mode(Gtk.SelectionMode.NONE)
        if before:
            before(view, column, cells)
        return view

    return made


def tabs(page, *others):
    """The buttons of the pages in the header."""
    segments = [piece("segment", text(name, "label"), states=["selected"] if name == page else []) for name in ("About", *others)]
    return piece("segmented-control", *segments, slot="pages")


def credit(role, *names, link=None):
    """Who did one kind of work; the one at `link` has an address."""
    numbers = {} if link is None else {"link": link}
    return piece("about-credit", text(role, "role"), *(text(name, "names") for name in names), slot="credits", numbers=numbers)


CREATED = credit("Created by", "Ada One", "Bo Two", link=1)
MADE = [CREATED, credit("Documented by", "Cy Three"), credit("Translated by", "Ed Five"), credit("Design by", "Di Four")]
SOLID = {"solid": 1}
PAGE = {"solid": 1, "page": 1}
LONG = "A line of a license that is longer than the dialog is wide, so that it wraps when the application says so."


def edited(view, column, _cells):
    """Opens the editor of the first cell once the view is on the screen."""
    view.connect("map", lambda _: GLib.idle_add(lambda: view.set_cursor(Gtk.TreePath.new_first(), column, True)))


def shortcuts(mode):
    """The names of keys as this mode writes them."""

    def made(_states):
        store = Gtk.ListStore(int, int, int)
        for key, modifiers, code in (("a", Gtk.accelerator_parse("<Control>a").accelerator_mods, 38), ("F5", 0, 71)):
            store.append([Gtk.accelerator_parse(key).accelerator_key, int(modifiers), code])
        view = Gtk.TreeView(model=store, headers_visible=False)
        view.append_column(Gtk.TreeViewColumn(cell_renderer=Gtk.CellRendererAccel(accel_mode=mode), accel_key=0, accel_mods=1, keycode=2))
        view.get_selection().set_mode(Gtk.SelectionMode.NONE)
        return view

    return made


def square(color):
    """A picture of 16 pixels in one color, as the property still takes it."""
    return GdkPixbuf.Pixbuf.new_from_bytes(GLib.Bytes.new(bytes(color) * 256), GdkPixbuf.Colorspace.RGB, False, 8, 16, 16, 48)


def folders(_states):
    """A row whose icon tells whether it is open: the first is, the second is not."""
    store = Gtk.TreeStore(str, bool)
    for name in ("Open", "Closed"):
        store.append(store.append(None, [name, True]), ["Child", False])
    view = Gtk.TreeView(model=store, headers_visible=False)
    column = Gtk.TreeViewColumn()
    cells = Gtk.CellRendererPixbuf(pixbuf_expander_open=square((0, 160, 0)), pixbuf_expander_closed=square((200, 0, 0)))
    column.pack_start(cells, False)
    column.add_attribute(cells, "is-expander", 1)
    words = Gtk.CellRendererText()
    column.pack_start(words, True)
    column.add_attribute(words, "text", 0)
    view.append_column(column)
    view.get_selection().set_mode(Gtk.SelectionMode.NONE)
    view.expand_row(Gtk.TreePath.new_first(), False)
    return view


def combo_cell(has_entry):
    def made(_states):
        choices = Gtk.ListStore(str)
        for name in ("One", "Two"):
            choices.append([name])
        return cell(Gtk.CellRendererCombo, "text", str, "One", "Two", before=edited, model=choices, text_column=0, has_entry=has_entry, editable=True)(())

    return made


def applications():
    """Three applications for plain texts, in the folder of the user that the host has for itself."""
    folder = os.path.join(GLib.get_user_data_dir(), "applications")
    os.makedirs(folder, exist_ok=True)
    for name in ("Alpha", "Beta", "Gamma"):
        types = "" if name == "Gamma" else "MimeType=text/plain;\n"
        with open(f"{folder}/{name.lower()}.desktop", "w") as file:
            file.write(f"[Desktop Entry]\nType=Application\nName={name}\nExec=true %f\nIcon={BLOCK}\n{types}")
    with open(f"{folder}/mimeapps.list", "w") as file:
        file.write("[Default Applications]\ntext/plain=alpha.desktop\n")
    # The index of the types, which the desktop makes when an application is installed.
    with open(f"{folder}/mimeinfo.cache", "w") as file:
        file.write("[MIME Cache]\ntext/plain=alpha.desktop;beta.desktop;\n")


# A type that no application of the host opens.
UNOPENED = "text/html"


def chooser(heading=None, content_type="text/plain"):
    def made(_states):
        applications()
        dialog = Gtk.AppChooserDialog.new_for_content_type(None, Gtk.DialogFlags.MODAL, content_type)
        if heading:
            dialog.set_heading(heading)
        return dialog

    return made


def choices(content_type="text/plain", **given):
    def made(_states):
        applications()
        return Gtk.AppChooserWidget(content_type=content_type, **given)

    return made


def app_button(content_type="text/plain", **given):
    def made(states):
        applications()
        return dress(Gtk.AppChooserButton(content_type=content_type, **given), states)

    return made


def app(name, *states):
    return piece("app-row", {"block": 32, "slot": "icon"}, text(name, "label"), states=list(states))


def heading(name):
    return piece("app-row", text(name, "label"), variant="heading")


def asking(*rows, title=None):
    """What stands in the dialog. Nothing can be selected in an empty list, and the list has the focus."""
    buttons = [piece("button", text("Cancel"), slot="actions"), piece("button", text("Select"), slot="actions", variant="suggested", states=[] if rows else ["disabled"])]
    return [*([text(title, "heading")] if title else []), *rows, *([] if rows else [text("No applications found for “HTML document” files", "empty")]),
            piece("button", text("View All Apps"), slot="view-all"), *buttons]


RECOMMENDED = [heading("Recommended Apps"), app("Alpha", "selected"), app("Beta")]
FOCUSED = [heading("Recommended Apps"), app("Alpha", "selected", "focused"), app("Beta")]
# Each group has its own rows, so an application comes back in the next one.
GROUPS = [heading("Default App"), app("Alpha", "selected"), heading("Recommended Apps"), app("Alpha"), app("Beta"), heading("Other Apps"), app("Alpha"), app("Beta"), app("Gamma")]


# The faces that the list shows from its place on, which is one row down at the chosen one.
# The faces of the font in the order of the list, with the weight that each word stands for.
FACES = {"Regular": 400, "Medium": 500, "SemiBold": 600, "Bold": 700, "ExtraBold": 800, "Black": 900, "Thin Italic": 100}


def named(style, weight):
    """The row of a face, whose name stands in that face."""
    slant = {"slant": "italic"} if style.endswith("Italic") else {}
    return {**text(f"Adwaita Sans {style}"), "face": {"family": "Adwaita Sans", "weight": weight, **slant}}


def at_rest(widget):
    """Leaves out the mark of a scrolled place, which GTK shows only while a list moves."""
    child = widget.get_first_child()
    while child:
        if isinstance(child, Gtk.ScrolledWindow):
            child.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.EXTERNAL)
        at_rest(child)
        child = child.get_next_sibling()


def fonts(states):
    widget = Gtk.FontChooserWidget(font="Adwaita Sans 11", preview_text="Text")
    at_rest(widget)
    return dress(widget, states)


def flat(cell):
    """A row of a list, which has no arrow and no room for one."""
    return piece("tree-item", cell, numbers={"flat": 1})


# A row without a picture keeps its place free.
NO_PICTURE = "#00000000"


def opened(name, *below, state="expanded", color="#00a000"):
    """A row of a tree with its picture, and the rows below it."""
    return piece("tree-item", {"block": {"width": 16, "height": 16, "color": color}, "slot": "icon"}, text(name, "title"), *below, states=[state] if state else [], **({"slot": "content"} if color == NO_PICTURE else {"numbers": {"children": 1}}))


# An editor lies over its cell, and GTK draws the cell below it as well.
EDITOR = "the editor is laid out anew while it opens, and two runs differ"

# The pulses of a spinner cell until it looks the same again.
TURN = 12
ALL = {"show_default": True, "show_recommended": True, "show_fallback": True, "show_other": True}
SYSTEM = {"system_information": "System one\nSystem two"}

DIALOGS = [
    # The pages behind the buttons of an about dialog.
    Spec("about-dialog", "Gtk.AboutDialog", about(None, website="https://example.org", website_label="Website", copyright="2026", **CREDITS, **SYSTEM), name="first", stage="window",
         numbers=SOLID, texts={"title": "App", "version": "1.0", "website": "Website", "legal": "2026"}, content=[text("Text"), tabs("About", "Credits", "System")]),
    Spec("about-dialog", "Gtk.AboutDialog:authors, documenters, artists, translator-credits", about("Credits", **CREDITS), name="credits", stage="window",
         numbers=PAGE, texts={"title": "App"}, content=[tabs("Credits", "Credits"), *MADE]),
    Spec("about-dialog", "Gtk.AboutDialog:authors", about("Credits", authors=CREDITS["authors"]), name="authors", stage="window",
         numbers=PAGE, texts={"title": "App"}, content=[tabs("Credits", "Credits"), CREATED]),
    Spec("about-dialog", "Gtk.AboutDialog:license", about("License", license="First line\nSecond line"), name="license", stage="window",
         numbers=PAGE, texts={"title": "App", "document": "First line\nSecond line"}, content=[tabs("License", "License")]),
    Spec("about-dialog", "Gtk.AboutDialog:license, wrap-license", about("License", license=LONG, wrap_license=True), name="license-wrapped", stage="window",
         numbers={**PAGE, "wrapped": 1}, texts={"title": "App", "document": LONG}, content=[tabs("License", "License")]),
    Spec("about-dialog", "Gtk.AboutDialog:system-information", about("System", **SYSTEM), name="system", stage="window",
         numbers=PAGE, texts={"title": "App", "document": SYSTEM["system_information"]}, content=[tabs("System", "System")]),
    # What GTK writes for a license that it knows stands on the first page or on one of its own.
    *[Spec("about-dialog", "Gtk.AboutDialog:license-type", lambda _states, kind=kind: Gtk.AboutDialog(program_name="App", license_type=kind), name=f"type-{name}", stage="window",
           numbers=SOLID, texts={"title": "App", "license": NAMES[name.upper().replace("-", "_")]}) for name, kind in known(Gtk.License, NAMES).items()],
    # A button for a permission: to give back, to ask for, and one that nobody can ask for.
    Spec("button", "Gtk.LockButton, held", lock(True, False, True), variant="lock", name="held", numbers={"held": 1}, states=[(), ("hovered",), ("pressed",), ("focused",)]),
    Spec("button", "Gtk.LockButton, not held", lock(False, True, False), variant="lock", name="asked", states=[(), ("hovered",)]),
    Spec("button", "Gtk.LockButton, not to be had", lock(False, False, False), variant="lock", name="refused"),
    Spec("button", "Gtk.LockButton:text-lock", lock(True, False, True, text_lock="Close"), variant="lock", name="held-text", numbers={"held": 1}, texts={"lock": "Close"}),
    Spec("button", "Gtk.LockButton:text-unlock", lock(False, True, False, text_unlock="Open"), variant="lock", name="asked-text", texts={"unlock": "Open"}),
    # Cells that draw themselves.
    *[Spec("tree", "Gtk.CellRendererSpinner:active, pulse", cell(Gtk.CellRendererSpinner, "pulse", int, at, active=active), name=f"spinner-{at}" if active else "spinner-off",
           content=[flat(piece("progress-ring", variant="cell", slot="cells", numbers={"turn": at / TURN, **({} if active else {"off": 1})}))], width=WIDTH, height=40)
      for at, active in ((0, True), (3, True), (6, True), (0, False))],
    *[Spec("tree", "Gtk.CellRendererProgress:pulse", cell(Gtk.CellRendererProgress, "pulse", int, at, text="Text"), name=f"progress-pulse-{at}",
           content=[flat(piece("progress-bar", text("Text", "text"), variant="cell", slot="cells", numbers={"pulsing": 1, **({"bounce": bounce} if at else {})}))], width=WIDTH, height=40)
      for at, bounce in ((0, 0), (1, 1 / 12), (3, 3 / 12), (10, 10 / 12), (30, 6 / 12))],
    *[Spec("tree", "Gtk.CellRendererAccel:accel-mode", shortcuts(mode), name=f"accel-{name}",
           content=[flat(text(words, "cells")) for words in ("Ctrl+A", "F5")], width=WIDTH, height=60) for name, mode in known(Gtk.CellRendererAccelMode, MODES).items()],
    Spec("tree", "Gtk.CellRendererPixbuf:pixbuf-expander-open, pixbuf-expander-closed", folders, name="expander-pictures",
         content=[opened("Open", opened("Child", state=None, color=NO_PICTURE)), opened("Closed", state=None)], width=WIDTH, height=90),
    *[Spec("tree", "Gtk.CellRendererCombo:has-entry", combo_cell(has_entry), name="edited-combo-entry" if has_entry else "edited-combo", limit=EDITOR,
           content=[flat(piece("drop-down-list", text("One", "text"), slot="cells", states=["focused"] if has_entry else [], numbers={"editor": 1, "entry" if has_entry else "cell": 1})), flat(text("Two", "cells"))], width=WIDTH, height=80) for has_entry in (False, True)],
    *[Spec("tree", "Gtk.CellRendererSpin:digits", cell(Gtk.CellRendererSpin, "text", str, "1.5", before=edited, editable=True, digits=digits,
                                                         adjustment=Gtk.Adjustment(value=1.5, lower=0, upper=10, step_increment=0.5)), name=f"edited-spin-{digits}", limit=EDITOR,
           content=[flat(piece("number-field", text(words, "text"), slot="cells", states=["focused"], numbers={"cell": 1}))], width=WIDTH, height=60) for digits, words in ((0, "2"), (2, "1.50"))],
    # The applications that can open a file.
    Spec("app-picker", "Gtk.AppChooserDialog", chooser(), variant="dialog", stage="window", content=asking(*FOCUSED)),
    Spec("app-picker", "Gtk.AppChooserDialog:heading", chooser("Heading"), variant="dialog", name="heading", stage="window", content=asking(*FOCUSED, title="Heading")),
    Spec("app-picker", "Gtk.AppChooserDialog, no application", chooser(content_type=UNOPENED), variant="dialog", name="none", stage="window", content=asking()),
    Spec("app-picker", "Gtk.AppChooserWidget", choices(), width=WIDTH, height=300, content=RECOMMENDED),
    Spec("app-picker", "Gtk.AppChooserWidget, no application", choices(UNOPENED), name="none", width=WIDTH, height=300, content=[text("No apps found for “HTML document”.", "empty")]),
    Spec("app-picker", "Gtk.AppChooserWidget:show-default, show-recommended, show-fallback, show-other", choices(**ALL), name="all", width=WIDTH, height=460, content=GROUPS),
    Spec("app-picker", "Gtk.AppChooserWidget:show-all", choices(show_all=True), name="flat", width=WIDTH, height=300,
         content=[app("Alpha", "selected"), app("Alpha"), app("Beta"), app("Beta"), app("Gamma")]),
    Spec("drop-down-list", "Gtk.AppChooserButton", app_button(), name="apps", states=[(), ("disabled",)], width=WIDTH,
         content=[{"block": 16, "slot": "icon"}, text("Alpha", "text")]),
    # The families of a font map.
    Spec("font-picker", "Gtk.FontChooserWidget", fonts, width=480, height=400, numbers={"chosen": 0, "size": 11, "scrolled": 1, "every-font": 1},
         content=[*(named(*face) for face in FACES.items()), text("Text", "text"), text("11", "size")]),
]
