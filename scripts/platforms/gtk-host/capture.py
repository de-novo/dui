"""Draws a widget offscreen into a PNG, through GTK's own snapshot and render node API."""
from gi.repository import Gdk, GLib, Graphene, Gsk, Gtk

MARGIN = 8


def settle(widget, frames=3):
    """Runs the main loop until the frame clock has drawn some frames."""
    seen = [0]

    def tick(*_):
        seen[0] += 1
        return seen[0] < frames

    widget.queue_resize()
    widget.add_tick_callback(tick)
    context = GLib.MainContext.default()
    limit = GLib.get_monotonic_time() + 3_000_000
    while seen[0] < frames and GLib.get_monotonic_time() < limit:
        context.iteration(False)
    if seen[0] < frames:
        raise RuntimeError(f"{widget.get_css_name()} was not drawn")


def rect(x, y, width, height):
    return Graphene.Rect().init(x, y, width, height)


class Camera:
    """Draws with the cairo renderer: it needs no GPU and gives the same pixels each time."""

    def __init__(self, scale):
        self.scale = scale
        self.renderer = Gsk.CairoRenderer.new()
        self.renderer.realize_for_display(Gdk.Display.get_default())

    def picture(self, layers, width, height, path):
        """Paints `layers`, each a colour or a `(paintable, x, y, width, height)`."""
        snapshot = Gtk.Snapshot()
        snapshot.scale(self.scale, self.scale)
        for layer in layers:
            if isinstance(layer, Gdk.RGBA):
                snapshot.append_color(layer, rect(0, 0, width, height))
                continue
            paintable, x, y, own_width, own_height = layer
            snapshot.save()
            snapshot.translate(Graphene.Point().init(x, y))
            paintable.snapshot(snapshot, own_width, own_height)
            snapshot.restore()
        view = rect(0, 0, round(width * self.scale), round(height * self.scale))
        self.renderer.render_texture(snapshot.to_node(), view).save_to_png(path)
