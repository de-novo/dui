"""Where a tree view writes the texts of its cells, which are no widgets of their own: this
follows from the public answers of the view and its cell renderers."""
from gi.repository import Gtk


def place(view, column, renderer, path):
    """The layout of one text and its place in the view: the area that the renderer aligns in its
    cell, without its padding. `None` for a cell that shows no text."""
    model = view.get_model()
    column.cell_set_cell_data(model, model.get_iter(path), False, False)
    words = renderer.get_property("text")
    if not words:
        return None
    area = renderer.get_aligned_area(view, Gtk.CellRendererState(0), view.get_cell_area(path, column))
    x, y = view.convert_bin_window_to_widget_coords(area.x, area.y)
    layout = view.create_pango_layout(words)
    return layout, (x, y, area.width, area.height), renderer.get_padding()


def rows(view):
    """The paths of the rows on the screen, from the top down."""
    found = []

    def visit(model, path, _at):
        above = path.copy()
        while above.up() and above.get_depth() > 0:
            if not view.row_expanded(above):
                return False
        found.append(path.copy())
        return False

    view.get_model().foreach(visit)
    return found


def texts(view):
    """The layout of the text in each cell and its place in the view. A renderer that shares its column
    with another one has a place that the view does not tell, and is left out."""
    for path in rows(view):
        for column in view.get_columns():
            renderers = column.get_cells()
            if len(renderers) != 1 or not isinstance(renderers[0], Gtk.CellRendererText):
                continue
            found = place(view, column, renderers[0], path)
            if found is None:
                continue
            layout, (x, y, _, _), (across, down) = found
            yield layout, x + across, y + down
