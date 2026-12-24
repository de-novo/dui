"""What GTK answers about a widget through its public API, in logical pixels."""
from gi.repository import Graphene, Gtk, Pango

import cell_texts
from spec import descendants


def number(value):
    value = round(value, 4)
    return int(value) if value == int(value) else value


def hex_of(color):
    parts = [color.red, color.green, color.blue, color.alpha]
    values = [max(0, min(255, round(part * 255))) for part in parts]
    return "#" + "".join(f"{value:02x}" for value in (values if values[3] < 255 else values[:3]))


def box(x, y, width, height):
    return {"x": number(x), "y": number(y), "width": number(width), "height": number(height)}


def origin(widget):
    """Where the border box begins. A widget's own coordinates start at its content box."""
    ok, found = widget.compute_bounds(widget)
    return (found.origin.x, found.origin.y) if ok else (0, 0)


def bounds(widget, inside):
    """The border box, from the top left of the border box of `inside`."""
    ok, found = widget.compute_bounds(inside)
    if not ok:
        return None
    left, top = origin(inside)
    return box(found.origin.x - left, found.origin.y - top, found.size.width, found.size.height)


def surface_place(widget, native):
    """Where the top left of a widget lies on the surface of its window or popover."""
    _, found = widget.compute_bounds(native)
    left, top = native.get_surface_transform()
    return found.origin.x + left, found.origin.y + top


def opened_place(subject, opened, widget):
    """Where a part of what a widget opened lies, from the top left of that widget. The surface of
    a popover or a tooltip has its place on that of the window."""
    popup = opened.get_surface()
    x, y = surface_place(subject, opened)
    left, top = surface_place(widget, widget.get_root())
    place = {"x": number(popup.get_position_x() + x - left), "y": number(popup.get_position_y() + y - top)}
    # The arrow stands beside the content, in the coordinates of that.
    arrow = next((one for one in descendants(opened) if one.get_css_name() == "arrow" and one.get_mapped() and one.get_width() > 0), None)
    return {**place, **({"arrow": bounds(arrow, subject)} if arrow else {})}


def content_point(widget, inside):
    _, at = widget.compute_point(inside, Graphene.Point().init(0, 0))
    left, top = origin(inside)
    return at.x - left, at.y - top


def content(widget, inside):
    """The content box: `get_width` leaves out margin, border and padding."""
    return box(*content_point(widget, inside), widget.get_width(), widget.get_height())


def font(widget):
    described = widget.get_pango_context().get_font_description()
    size = described.get_size() / Pango.SCALE
    if not described.get_size_is_absolute():
        size *= Gtk.Settings.get_default().props.gtk_xft_dpi / 1024 / 72
    return {"family": described.get_family(), "size": number(size), "weight": int(described.get_weight())}


def label(widget, inside):
    """Where a label draws its text: the logical rect and baseline of its layout."""
    left, top = content_point(widget, inside)
    x, y = widget.get_layout_offsets()
    _, logical = widget.get_layout().get_pixel_extents()
    baseline = widget.get_layout().get_baseline() / Pango.SCALE
    return {
        "frame": box(left + x + logical.x, top + y + logical.y, logical.width, logical.height),
        "text": widget.get_layout().get_text(),
        "font": font(widget),
        "baseline": number(top + y + baseline),
    }


def cells(view, inside):
    """The texts in the cells of a tree view, as `label` tells those of a label."""
    left, top = content_point(view, inside)
    for layout, x, y in cell_texts.texts(view):
        _, logical = layout.get_pixel_extents()
        yield {"frame": box(left + x + logical.x, top + y + logical.y, logical.width, logical.height), "text": layout.get_text(),
               "font": font(view), "baseline": number(top + y + layout.get_baseline() / Pango.SCALE)}


def is_scrolled_away(one):
    """Whether a scrolled window around the widget shows no part of it."""
    view = one.get_ancestor(Gtk.ScrolledWindow)
    if view is None:
        return False
    ok, frame = one.compute_bounds(view)
    return ok and (frame.origin.y + frame.size.height <= 0 or frame.origin.y >= view.get_height())


def labels(widget):
    found, views = [], []
    for one in descendants(widget):
        if not one.get_mapped() or one.get_width() == 0 or is_scrolled_away(one):
            continue
        if isinstance(one, Gtk.Label) and one.get_text():
            found.append(label(one, widget))
        elif isinstance(one, (Gtk.Text, Gtk.TextView, Gtk.Inscription)):
            entry = {"frame": bounds(one, widget), "font": font(one)}
            found.append({**entry, "text": one.get_text()} if isinstance(one, Gtk.Text) and one.get_text() else entry)
        elif isinstance(one, Gtk.TreeView):
            views.append(one)
    # The texts of cells come after those that are widgets.
    return [*found, *(text for view in views for text in cells(view, widget))]


def nodes(widget):
    """Every mapped widget inside the control: its CSS name and classes, which the class
    documentation lists, its border box and, when another, its content box."""
    found = []
    for one in descendants(widget):
        if not one.get_mapped() or not one.get_child_visible():
            continue
        frame, inner = bounds(one, widget), content(one, widget)
        entry = {"name": one.get_css_name(), "frame": frame}
        if one.get_css_classes():
            entry["classes"] = one.get_css_classes()
        if inner != frame:
            entry["content"] = inner
        if one.get_opacity() != 1:
            entry["opacity"] = number(one.get_opacity())
        found.append(entry)
    return found


def colors(widget):
    """The text colour of each mapped widget that shows text or an icon, by its place."""
    shown = (Gtk.Label, Gtk.Text, Gtk.TextView, Gtk.Inscription, Gtk.Image)
    mapped = [one for one in descendants(widget) if one.get_mapped() and one.get_child_visible()]
    return {str(at): hex_of(one.get_color()) for at, one in enumerate(mapped) if isinstance(one, shown)}
