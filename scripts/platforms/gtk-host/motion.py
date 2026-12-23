"""How GTK's own animations move: samples of a revealer, a stack, a switch and a spinner.

    motion.py OUT

Two plain boxes, red and green, stand for the application's pages. After each frame the widget
is drawn offscreen, and the runs of color along its middle row and column are recorded with the
time of the frame clock, so a sample belongs to one exact moment. Only the public API and drawn
pixels are used; motion-facts.mjs finds the curves.
"""
import json
import math
import os
import sys

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gsk", "4.0")
from gi.repository import Gdk, GLib, Gsk, Gtk  # noqa: E402

from capture import rect, settle  # noqa: E402
from host import Stage  # noqa: E402

SIZE = (120, 80)
# Long enough for many frames. The default durations are recorded apart.
DURATION = 1000
RED, GREEN = "#ff0000", "#00ff00"


def paper(color, width=SIZE[0], height=SIZE[1]):
    """A box of one color that asks for this size."""
    fill = Gdk.RGBA()
    fill.parse(color)
    area = Gtk.Picture(paintable=Gdk.MemoryTexture.new(
        1, 1, Gdk.MemoryFormat.R8G8B8A8, GLib.Bytes.new(bytes([round(part * 255) for part in (fill.red, fill.green, fill.blue, 1)])), 4))
    area.set_content_fit(Gtk.ContentFit.FILL)
    area.set_size_request(width, height)
    return area


class Eye:
    """Reads the pixels of a widget without writing a picture."""

    def __init__(self):
        self.renderer = Gsk.CairoRenderer.new()
        self.renderer.realize_for_display(Gdk.Display.get_default())

    def pixels(self, widget, width, height, scale=1):
        snapshot = Gtk.Snapshot()
        snapshot.scale(scale, scale)
        Gtk.WidgetPaintable.new(widget).snapshot(snapshot, max(widget.get_width(), 1), max(widget.get_height(), 1))
        node = snapshot.to_node()
        if node is None:
            return None
        texture = self.renderer.render_texture(node, rect(0, 0, width * scale, height * scale))
        loader = Gdk.TextureDownloader.new(texture)
        loader.set_format(Gdk.MemoryFormat.R8G8B8A8)
        data, stride = loader.download_bytes()
        return data.get_data(), stride


def runs(colors):
    """`[[color, count], ...]`"""
    found = []
    for color in colors:
        if found and found[-1][0] == color:
            found[-1][1] += 1
        else:
            found.append([color, 1])
    return found


def cross(eye, widget, room):
    """The colors along the middle row and the middle column of the room of a widget."""
    width, height = room
    read = eye.pixels(widget, width, height)
    if read is None:
        return {"row": [], "column": []}
    data, stride = read
    pixel = lambda x, y: data[y * stride + 4 * x:y * stride + 4 * x + 4].hex()  # noqa: E731
    return {"row": runs([pixel(x, height // 2) for x in range(width)]), "column": runs([pixel(width // 2, y) for y in range(height)])}


def record(stage, widget, start, look, done, limit=4000):
    """Starts an animation and looks at the widget after each frame until it is `done`."""
    settle(stage.window)
    clock, loop, samples = widget.get_frame_clock(), GLib.MainContext.default(), []

    def after(clock):
        samples.append({"at": clock.get_frame_time() / 1000, **look()})

    begun = GLib.get_monotonic_time() / 1000
    handler = clock.connect("after-paint", after)
    clock.begin_updating()
    start()
    while not (done() and len(samples) > 3) and GLib.get_monotonic_time() / 1000 < begun + limit:
        loop.iteration(True)
    clock.end_updating()
    clock.disconnect(handler)
    return {"begun": begun, "samples": samples}


def stand(stage, widget):
    """Puts a widget on the stage at its own size, with nothing around it."""
    widget.set_halign(Gtk.Align.START)
    widget.set_valign(Gtk.Align.START)
    stage.room.append(widget)


def revealer(stage, eye, kind, reveal):
    widget = Gtk.Revealer(child=paper(RED), transition_type=kind, transition_duration=DURATION, reveal_child=not reveal)
    stand(stage, widget)
    look = lambda: {"size": [widget.get_width(), widget.get_height()], **cross(eye, widget, SIZE)}  # noqa: E731
    return record(stage, widget, lambda: widget.set_reveal_child(reveal), look, lambda: widget.get_child_revealed() == reveal)


def stack(stage, eye, kind, forward, interpolate=False):
    widget = Gtk.Stack(transition_type=kind, transition_duration=DURATION, hhomogeneous=not interpolate, vhomogeneous=not interpolate,
                       interpolate_size=interpolate)
    first, second = paper(RED), paper(GREEN, *((40, 40) if interpolate else SIZE))
    for page in (first, second):
        widget.add_child(page)
    widget.set_visible_child(first if forward else second)
    stand(stage, widget)
    look = lambda: {"size": [widget.get_width(), widget.get_height()], **cross(eye, widget, SIZE)}  # noqa: E731
    return record(stage, widget, lambda: widget.set_visible_child(second if forward else first), look, lambda: not widget.get_transition_running())


def switch(stage, eye, active):
    widget = Gtk.Switch(active=not active)
    stand(stage, widget)
    settle(stage.window)
    room = (widget.get_width(), widget.get_height())
    until = GLib.get_monotonic_time() / 1000 + 900
    return record(stage, widget, lambda: widget.set_active(active), lambda: cross(eye, widget, room), lambda: GLib.get_monotonic_time() / 1000 > until)


def spinner(stage, eye):
    """The strongest ink of the ring in each of 72 directions."""
    widget = Gtk.Spinner(spinning=True)
    widget.set_size_request(64, 64)
    stand(stage, widget)

    def look():
        read = eye.pixels(widget, 64, 64, 2)
        if read is None:
            return {"turn": []}
        data, stride = read
        ring = [0] * 72
        for y in range(128):
            for x in range(128):
                alpha = data[y * stride + 4 * x + 3]
                angle = math.atan2(x - 63.5, 63.5 - y) / math.tau % 1
                ring[int(angle * 72)] = max(ring[int(angle * 72)], alpha)
        return {"turn": ring}

    until = GLib.get_monotonic_time() / 1000 + 3500
    return record(stage, widget, lambda: None, look, lambda: GLib.get_monotonic_time() / 1000 > until)


def nicks(enum):
    values = getattr(enum, "__enum_values__", None)
    return {one.value_nick: one for one in (values.values() if values else enum)}


def main():
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    Gtk.init()
    stage, eye = Stage("libadwaita"), Eye()
    stage.room.remove_css_class("background")
    stage.scheme(False)
    settings = Gtk.Settings.get_default()
    settings.props.gtk_enable_animations = True
    found = {"defaults": {"revealer": Gtk.Revealer().get_transition_duration(), "stack": Gtk.Stack().get_transition_duration()}, "duration": DURATION, "size": SIZE}
    found["revealer"] = {f"{nick}-{'show' if way else 'hide'}": measure(stage, revealer, eye, kind, way)
                         for nick, kind in nicks(Gtk.RevealerTransitionType).items() for way in (True, False)}
    found["stack"] = {f"{nick}-{'forward' if way else 'back'}": measure(stage, stack, eye, kind, way)
                      for nick, kind in nicks(Gtk.StackTransitionType).items() for way in (True, False)}
    found["stack"]["crossfade-size"] = measure(stage, stack, eye, Gtk.StackTransitionType.CROSSFADE, True, True)
    found["switch"] = {name: measure(stage, switch, eye, way) for name, way in (("on", True), ("off", False))}
    found["spinner"] = {"spinning": measure(stage, spinner, eye)}
    eye.renderer.unrealize()
    with open(f"{out}/motion.json", "w") as file:
        json.dump(found, file)
    print("gtk motion:", {name: len(group) for name, group in found.items() if name in ("revealer", "stack", "switch", "spinner")})


def measure(stage, act, *more):
    try:
        return act(stage, *more)
    finally:
        stage.clear()


if __name__ == "__main__":
    main()
