"""Lists, tables, trees, calendars and menus."""
from gi.repository import Gio, GLib, GObject, Gtk

from cases_buttons import dress
from spec import Spec, find, piece, text

WIDTH = 240


def list_box(states):
    box = Gtk.ListBox()
    for name in ("One", "Two", "Three"):
        box.append(Gtk.Label(label=name, xalign=0))
    box.select_row(box.get_row_at_index(1))
    return dress(box, states)


def list_row(states):
    box = Gtk.ListBox()
    box.append(Gtk.Label(label="Row", xalign=0))
    row = box.get_row_at_index(0)
    if "selected" in states:
        box.select_row(row)
    row.set_sensitive("disabled" not in states)
    return box


def tree(progress=None, sorted_by=None, expander=0, align=None, sortable=False):
    """A tree view with two columns: a name and, when asked, a progress cell."""
    store = Gtk.TreeStore(str, int)
    parent = store.append(None, ["Parent", 40])
    store.append(parent, ["Child", 70])
    view = Gtk.TreeView(model=store)
    name = Gtk.TreeViewColumn(title="Name", cell_renderer=Gtk.CellRendererText(), text=0)
    renderer = Gtk.CellRendererText() if progress is None else Gtk.CellRendererProgress(text=progress)
    if align is not None:
        renderer.set_property("text-xalign", align[0])
        renderer.set_property("text-yalign", align[1])
        renderer.set_property("height", 40)
    amount = Gtk.TreeViewColumn(title="Amount", cell_renderer=renderer)
    amount.add_attribute(renderer, "text" if progress is None else "value", 1)
    for column in (name, amount):
        column.set_fixed_width(WIDTH // 2)
        view.append_column(column)
    if sorted_by is not None:
        name.set_sort_indicator(True)
        name.set_sort_order(sorted_by)
    if sortable:
        name.set_sort_column_id(0)
    view.set_expander_column(view.get_column(expander))
    view.expand_all()
    return view


class Pair(GObject.Object):
    def __init__(self, name, amount):
        super().__init__()
        self.name, self.amount = name, amount


TITLES = (("Name", "name"), ("Amount", "amount"), ("A long title", "name"))


def column_view(states, names=("One", "Two"), expands=(True, True)):
    """A table with a column for each of `expands`: whether it takes a share of the width that
    the contents leave."""
    store = Gio.ListStore(item_type=Pair)
    for at, name in enumerate(names):
        store.append(Pair(name, str(at)))
    view = Gtk.ColumnView(model=Gtk.SingleSelection(model=store))
    for (title, key), expand in zip(TITLES, expands):
        factory = Gtk.SignalListItemFactory()
        factory.connect("setup", lambda _, item: item.set_child(Gtk.Label(xalign=0)))
        factory.connect("bind", lambda _, item, key=key: item.get_child().set_label(getattr(item.get_item(), key)))
        view.append_column(Gtk.ColumnViewColumn(title=title, factory=factory, expand=expand))
    return dress(view, states)


def table(name, expands, names=("One", "Two"), width=WIDTH):
    """The numbers `kept`, `kept-2` and so on name the columns that do not expand."""
    columns = [at for at, expand in enumerate(expands) if not expand]
    kept = {"kept" if at == 0 else f"kept-{at + 1}": column for at, column in enumerate(columns)}
    more = {"numbers": kept} if kept else {}

    def cells(*texts):
        return [text(one) for one in texts[:len(expands)]]

    rows = [piece("table-row", *cells(one, str(at), one), states=[] if at else ["selected"], **more) for at, one in enumerate(names)]
    header = piece("table-row", *cells(*(title for title, _ in TITLES)), variant="header", **more)
    return Spec("table", "Gtk.ColumnView" + (", Gtk.ColumnViewColumn:expand" if kept else ""), lambda states: column_view(states, names, expands),
                name=name, content=[header, *rows], width=width)


def calendar(states, month=4):
    widget = Gtk.Calendar()
    widget.select_day(GLib.DateTime.new_utc(2026, month, 15, 12, 0, 0))
    return dress(widget, states)


def menu_model():
    model, first, second = Gio.Menu(), Gio.Menu(), Gio.Menu()
    first.append("Open", "stage.open")
    first.append("Save", "stage.save")
    second.append("Close", "stage.close")
    model.append_section(None, first)
    model.append_section(None, second)
    return model


def popover_menu(states):
    menu = Gtk.PopoverMenu.new_from_model(menu_model())
    actions = Gio.SimpleActionGroup()
    for name in ("open", "close"):
        actions.add_action(Gio.SimpleAction.new(name, None))
    menu.insert_action_group("stage", actions)
    return menu


def menu_bar(states):
    model = Gio.Menu()
    for name in ("File", "Edit"):
        model.append_submenu(name, menu_model())
    return dress(Gtk.PopoverMenuBar.new_from_model(model), states)


def popover(states):
    widget = Gtk.Popover()
    widget.set_child(Gtk.Label(label="Content"))
    return widget


def menu_pieces(*first):
    return [piece("menu-item", text("Open", "label"), states=list(first)), piece("menu-item", text("Save", "label"), states=["disabled"]),
            piece("menu-separator"), piece("menu-item", text("Close", "label"))]


def tree_piece(expander=0, cell=lambda value: text(str(value), "cells")):
    """The rows of `tree` as the look holds them: a row, and its children inside it."""
    child = piece("tree-item", text("Child", "cells"), cell(70), slot="content", numbers={"depth": 1, "expander": expander})
    return piece("tree-item", text("Parent", "cells"), cell(40), child, states=["expanded"], numbers={"children": 1, "expander": expander})


def progress_piece(align=None):
    """The rows of `tree` with the amount as a bar in its cell; `align` also makes it higher."""
    more = {} if align is None else {"given": {"height": 40}}
    numbers = {"minimum": 0, "maximum": 100, **({} if align is None else {"textX": align[0], "textY": align[1]})}
    return tree_piece(cell=lambda value: piece("progress-bar", text("Text", "text"), slot="cells", variant="cell", numbers={"value": value, **numbers}, **more))


ITEMS = [piece("menu-bar-item", text("File", "label")), piece("menu-bar-item", text("Edit", "label"))]
TREE_HEADER = piece("table-row", text("Name"), text("Amount"), variant="tree-header")
TREE = [TREE_HEADER, tree_piece()]
ORDERS = {"ascending": Gtk.SortType.ASCENDING, "descending": Gtk.SortType.DESCENDING}
ALIGNS = {"start": (0, 0), "center": (0.5, 0.5), "end": (1, 1)}

# The rows of `list_box` and of `column_view` as the looks hold them.
LIST_ROWS = [piece("list-row", text("One")), piece("list-row", text("Two"), states=["selected"]), piece("list-row", text("Three"))]
TABLE = table(None, (True, True))
TABLE_ROWS = TABLE.content

LISTS = [
    Spec("list", "Gtk.ListBox", list_box, content=LIST_ROWS, width=WIDTH),
    Spec("list-row", "Gtk.ListBoxRow", list_row, states=[(), ("hovered",), ("selected",), ("selected", "hovered"), ("disabled",)],
         texts={"content": "Row"}, width=WIDTH, target=find("row"), subject=find("row")),
    Spec("tree", "Gtk.TreeView", lambda _: tree(), content=TREE, width=WIDTH),
    Spec("tree", "Gtk.TreeView:expander-column", lambda _: tree(expander=1), name="expander-second", content=[TREE_HEADER, tree_piece(expander=1)], width=WIDTH),
    *[Spec("tree", "Gtk.TreeViewColumn:sort-indicator, sort-order", lambda _, order=order: tree(sorted_by=order), name=name,
           content=[piece("table-row", text("Name"), text("Amount"), variant="tree-header", numbers={name: 0}), tree_piece()], width=WIDTH)
      for name, order in ORDERS.items()],
    *[Spec("tree", "Gtk.CellRendererProgress:text-xalign, text-yalign", lambda _, align=align: tree("Text", align=align),
           name=f"progress-{name}", content=[TREE_HEADER, progress_piece(align)], width=WIDTH) for name, align in ALIGNS.items()],
    Spec("tree", "Gtk.CellRendererProgress", lambda _: tree("Text"), name="progress-natural", content=[TREE_HEADER, progress_piece()], width=WIDTH),
    Spec("tree", "Gtk.TreeViewColumn:sort-column-id", lambda _: tree(sortable=True), name="sortable", content=TREE, width=WIDTH),
    TABLE,
    # Contents of other widths, a third column, and columns that keep the width of their content.
    table("three", (True, True, True), ("One", "A much longer name"), 400),
    table("kept", (False, False), width=400),
    table("one-kept", (False, True, True), width=400),
    Spec("calendar", "Gtk.Calendar", calendar, numbers={"firstWeekday": 3, "days": 30, "index": 14}, texts={"month": "April", "year": "2026"},
         content=[*(text(str(day), "before") for day in (29, 30, 31)), *(text(str(day), "after") for day in range(1, 10))]),
    # Before a month that begins on the first day of a week GTK shows a whole week.
    Spec("calendar", "Gtk.Calendar", lambda states: calendar(states, 3), name="sunday", numbers={"firstWeekday": 0, "days": 31, "index": 14},
         texts={"month": "March", "year": "2026"}, content=[*(text(str(day), "before") for day in range(22, 29)), *(text(str(day), "after") for day in range(1, 5))]),
    Spec("menu", "Gtk.PopoverMenu", popover_menu, content=menu_pieces(), stage="popover", subject=find("contents")),
    Spec("menu", "Gtk.PopoverMenu, the first item pointed at", popover_menu, name="pointed", states=[("hovered",)], content=menu_pieces("hovered"), stage="popover",
         subject=find("contents"), target=find("modelbutton")),
    Spec("popover", "Gtk.Popover", popover, stage="popover", texts={"content": "Content"}, subject=find("contents")),
    Spec("menu-bar", "Gtk.PopoverMenuBar", menu_bar, content=ITEMS, width=WIDTH),
    Spec("menu-bar", "Gtk.PopoverMenuBar, the first item pointed at", menu_bar, name="pointed", states=[("hovered",)],
         content=ITEMS, width=WIDTH, target=find("item")),
]
