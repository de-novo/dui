"""Lists, grids and tables that take their rows from a model and a factory."""
from gi.repository import Gdk, Gio, GLib, Gtk

from cases_buttons import dress
from cases_lists import ORDERS, TITLES, WIDTH, Pair
from spec import Spec, piece, text

NAMES = ("One", "Two", "Three")
BLUE = "#3584e4"
SECTIONS = ("Apple", "Avocado", "Banana")


def labels(show=lambda item: item.get_string()):
    """A factory that shows each item as a label."""
    factory = Gtk.SignalListItemFactory()
    factory.connect("setup", lambda _, item: item.set_child(Gtk.Label(xalign=0)))
    factory.connect("bind", lambda _, item: item.get_child().set_label(show(item.get_item())))
    return factory


def initials(show=lambda item: item.get_string()):
    """A factory for the title of a section: the first letter of its items."""
    factory = Gtk.SignalListItemFactory()
    factory.connect("setup", lambda _, header: header.set_child(Gtk.Label(xalign=0)))
    factory.connect("bind", lambda _, header: header.get_child().set_label(show(header.get_item())[0]))
    return factory


def by_initial(model, show=lambda item: item.get_string()):
    """The model with a section for each first letter."""

    def order(one, other, _):
        first, second = show(one)[0], show(other)[0]
        return (first > second) - (first < second)

    return Gtk.SortListModel(model=model, section_sorter=Gtk.CustomSorter.new(order, None))


def chosen(model, at):
    selection = Gtk.SingleSelection(model=model, autoselect=False, can_unselect=True)
    selection.set_selected(Gtk.INVALID_LIST_POSITION if at is None else at)
    return selection


def list_view(states, names=NAMES, at=1, sections=False):
    model = Gtk.StringList.new(list(names))
    view = Gtk.ListView(model=chosen(by_initial(model) if sections else model, at), factory=labels())
    if sections:
        view.set_header_factory(initials())
    return dress(view, states)


def grid_view(states, least=2, most=2, names=("One", "Two", "Three", "Four")):
    view = Gtk.GridView(model=chosen(Gtk.StringList.new(list(names)), 1), factory=labels(), min_columns=least, max_columns=most)
    return dress(view, states)


def square(side):
    """A picture of one colour."""
    return Gdk.MemoryTexture.new(side, side, Gdk.MemoryFormat.R8G8B8A8, GLib.Bytes.new(bytes((53, 132, 228, 255)) * side * side), 4 * side)


def icon_view(states, pictures=0, names=NAMES, columns=3):
    """An icon view with a picture of `pictures` pixels above each name."""
    store = Gtk.ListStore(str, Gdk.Texture)
    for name in names:
        store.append([name, square(pictures or 1)])
    view = Gtk.IconView(model=store, text_column=0, columns=columns)
    if pictures:
        cell = Gtk.CellRendererPixbuf()
        view.pack_start(cell, False)
        view.reorder(cell, 0)
        view.add_attribute(cell, "texture", 1)
    view.select_path(Gtk.TreePath.new_from_indices([1]))
    return dress(view, states)


# The names below each name. The first two rows open; the third has children and stays closed.
BELOW = {"Open": ("Inner",), "Inner": ("Leaf",), "Closed": ("Hidden",)}


def tree_list(states, **flags):
    root = Gtk.StringList.new(["Open", "Closed", "Plain"])

    def below(item):
        names = BELOW.get(item.get_string())
        return Gtk.StringList.new(list(names)) if names else None

    model = Gtk.TreeListModel.new(root, False, False, below)
    for at in (0, 1):
        model.get_row(at).set_expanded(True)
    factory = Gtk.SignalListItemFactory()
    factory.connect("setup", lambda _, item: item.set_child(Gtk.TreeExpander(child=Gtk.Label(xalign=0), **flags)))

    def bind(_, item):
        expander, row = item.get_child(), item.get_item()
        expander.set_list_row(row)
        expander.get_child().set_label(row.get_item().get_string())

    factory.connect("bind", bind)
    return dress(Gtk.ListView(model=chosen(model, None), factory=factory), states)


def compare_names(one, other, _):
    return (one.name > other.name) - (one.name < other.name)


def table_view(states, order=None, sections=False, sortable=0):
    """A table of two columns, sorted by the first one or with a title for each first letter.
    The first `sortable` columns can be sorted."""
    store = Gio.ListStore(item_type=Pair)
    for at, name in enumerate(SECTIONS if sections else ("One", "Two")):
        store.append(Pair(name, str(at)))
    view = Gtk.ColumnView()
    for title, key in TITLES[:2]:
        view.append_column(Gtk.ColumnViewColumn(title=title, factory=labels(lambda item, key=key: getattr(item, key)), expand=True))
    first = view.get_columns().get_item(0)
    for at in range(sortable):
        view.get_columns().get_item(at).set_sorter(Gtk.CustomSorter.new(compare_names, None))
    model = store
    if order is not None:
        first.set_sorter(Gtk.CustomSorter.new(compare_names, None))
        view.sort_by_column(first, order)
        model = Gtk.SortListModel(model=store, sorter=view.get_sorter())
    if sections:
        model = by_initial(store, lambda item: item.name)
        view.set_header_factory(initials(lambda item: item.name))
    view.set_model(chosen(model, None))
    return dress(view, states)


def rows(names, at=None):
    return [piece("list-row", text(name), variant="view", states=["selected"] if place == at else []) for place, name in enumerate(names)]


def cells(names, at, share=None, kind=None, picture=0):
    numbers = {"numbers": {"share": share} if share else {"picture": picture}} if share or picture else {}
    shown = [{"block": {"width": 16, "height": 16, "color": BLUE}, "slot": "icon"}] if picture else []
    return [piece("grid-cell", *shown, text(name, "title" if kind else None), states=["selected"] if place == at else [], **numbers, **({"variant": kind} if kind else {})) for place, name in enumerate(names)]


def section(name, **more):
    return piece("list-section-header", text(name), **more)


def table_rows(pairs, numbers=None, sections=False):
    head = piece("table-row", text("Name"), text("Amount"), variant="header", **({"numbers": numbers} if numbers else {}))
    rows, last = [head], None
    for name, amount in pairs:
        if sections and name[0] != last:
            last = name[0]
            rows.append(section(last, variant="table"))
        rows.append(piece("table-row", text(name), text(amount)))
    return rows


def branch(name, depth=0, opened=False, arrows=True, **more):
    """A row of a tree, as the look holds it. A hidden arrow leaves the room of a row without one."""
    numbers = {**({"children": 1} if arrows and name in BELOW else {}), **({"depth": depth} if depth else {}), **more}
    return piece("list-row", piece("tree-expander", text(name), states=["expanded"] if opened else [], numbers=numbers), variant="view")


def tree_rows(indents=True, **more):
    return [branch(name, depth if indents else 0, opened, **more) for name, depth, opened in (("Open", 0, True), ("Inner", 1, True), ("Leaf", 2, False), ("Closed", 0, False), ("Plain", 0, False))]


SECTIONED = [section("A"), *rows(SECTIONS[:2]), section("B"), *rows(SECTIONS[2:])]
LONG = ("One", "Two", "A longer name")

MODELS = [
    Spec("list", "Gtk.ListView", list_view, name="view", content=rows(NAMES, 1), width=WIDTH),
    Spec("list", "Gtk.ListView:header-factory", lambda states: list_view(states, SECTIONS, None, True), name="view-sections", content=SECTIONED, width=WIDTH),
    Spec("list", "Gtk.ListView, Gtk.TreeExpander", tree_list, name="view-tree", content=tree_rows(), width=WIDTH),
    Spec("list", "Gtk.ListView, Gtk.TreeExpander:indent-for-icon", lambda states: tree_list(states, indent_for_icon=False), name="view-tree-bare", content=tree_rows(bare=1), width=WIDTH),
    Spec("list", "Gtk.ListView, Gtk.TreeExpander:indent-for-depth", lambda states: tree_list(states, indent_for_depth=False), name="view-tree-flat", content=tree_rows(False), width=WIDTH),
    Spec("list", "Gtk.ListView, Gtk.TreeExpander:hide-expander", lambda states: tree_list(states, hide_expander=True), name="view-tree-hidden", content=tree_rows(arrows=False), width=WIDTH),
    Spec("grid-list", "Gtk.GridView", grid_view, name="view", content=cells(("One", "Two", "Three", "Four"), 1, 1 / 2), width=WIDTH),
    Spec("grid-list", "Gtk.GridView:max-columns", lambda states: grid_view(states, 1, 7), name="view-fit", content=cells(("One", "Two", "Three", "Four"), 1, 1 / 7), width=WIDTH),
    Spec("grid-list", "Gtk.GridView:max-columns", lambda states: grid_view(states, 1, 7, LONG), name="view-fit-long", content=cells(LONG, 1, 1 / 7), width=WIDTH),
    *[Spec("grid-list", "Gtk.IconView" + (", Gtk.CellRendererPixbuf:texture" if side else ":text-column"), lambda states, given=(side, names, columns): icon_view(states, *given),
           name=name, content=cells(names, 1, kind="icons", picture=side), variant="icons", width=WIDTH)
      for name, side, names, columns in (("text", 0, NAMES, 3), ("text-long", 0, LONG, 3), ("text-fit", 0, LONG, -1), (None, 32, NAMES, 3), ("large", 48, NAMES, 3), ("small", 16, LONG, 3))],
    *[Spec("table", "Gtk.ColumnView.sort_by_column", lambda states, order=order: table_view(states, order), name=f"sorted-{name}",
           content=table_rows([("One", "0"), ("Two", "1")][::1 if name == "ascending" else -1], {name: 0}), width=WIDTH) for name, order in ORDERS.items()],
    Spec("table", "Gtk.ColumnViewColumn:sorter", lambda states: table_view(states, sortable=2), name="sortable", content=table_rows([("One", "0"), ("Two", "1")], {"sortable": 0, "sortable-2": 1}), width=WIDTH),
    Spec("table", "Gtk.ColumnView:header-factory", lambda states: table_view(states, sections=True), name="sections",
         content=table_rows([(name, str(at)) for at, name in enumerate(SECTIONS)], sections=True), width=WIDTH),
]
