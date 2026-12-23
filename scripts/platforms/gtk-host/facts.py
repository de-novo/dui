"""What GTK answers about a widget through its public API, in logical pixels."""
from gi.repository import Graphene, Gtk, Pango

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


def bounds(widget, inside):
    ok, found = widget.compute_bounds(inside)
    if not ok:
        return None
    return box(found.origin.x, found.origin.y, found.size.width, found.size.height)


def content(widget, inside):
    """The content box: `get_width` leaves out margin, border and padding."""
    ok, at = widget.compute_point(inside, Graphene.Point().init(0, 0))
    return box(at.x, at.y, widget.get_width(), widget.get_height()) if ok else None


def font(widget):
    described = widget.get_pango_context().get_font_description()
    size = described.get_size() / Pango.SCALE
    if not described.get_size_is_absolute():
        size *= Gtk.Settings.get_default().props.gtk_xft_dpi / 1024 / 72
    return {"family": described.get_family(), "size": number(size), "weight": int(described.get_weight())}


def label(widget, inside):
    """Where a label draws its text: the logical rect and baseline of its layout."""
    ok, origin = widget.compute_point(inside, Graphene.Point().init(0, 0))
    x, y = widget.get_layout_offsets()
    _, logical = widget.get_layout().get_pixel_extents()
    baseline = widget.get_layout().get_baseline() / Pango.SCALE
    return {
        "frame": box(origin.x + x + logical.x, origin.y + y + logical.y, logical.width, logical.height),
        "text": widget.get_layout().get_text(),
        "font": font(widget),
        "baseline": number(origin.y + y + baseline),
    }


def labels(widget):
    found = []
    for one in descendants(widget):
        if not one.get_mapped() or one.get_width() == 0:
            continue
        if isinstance(one, Gtk.Label) and one.get_text():
            found.append(label(one, widget))
        elif isinstance(one, (Gtk.Text, Gtk.TextView, Gtk.Inscription)):
            found.append({"frame": bounds(one, widget), "font": font(one)})
    return found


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
