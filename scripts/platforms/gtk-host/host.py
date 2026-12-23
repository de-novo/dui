"""The GTK 4 reference host: draws standard controls offscreen and writes pictures and facts.

    host.py OUT --scale 1|2 [--theme libadwaita|gtk] [--only kind,kind]

It uses the public GTK 4 and libadwaita API through GObject introspection and needs an X or
Wayland display, such as Xvfb. Light and dark come from the public colour scheme API, and the
`inactive` scenes from the `backdrop` state that a window without the focus has.
"""
import argparse
import json
import os
import platform

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gsk", "4.0")
from gi.repository import Gdk, Gtk, Pango  # noqa: E402

from capture import MARGIN, Camera, settle  # noqa: E402
import cases  # noqa: E402
import facts  # noqa: E402
from spec import apply_input  # noqa: E402

BACKDROP = Gtk.StateFlags.BACKDROP
# A control over black and over white gives the opacity of what it paints.
PLAIN = {"black": "#000000", "white": "#ffffff"}


class Stage:
    """The window the controls stand in, in one colour scheme at a time."""

    def __init__(self, theme):
        self.adw = None
        if theme == "libadwaita":
            gi.require_version("Adw", "1")
            from gi.repository import Adw

            Adw.init()
            self.adw = Adw
        settings = Gtk.Settings.get_default()
        settings.props.gtk_enable_animations = False
        settings.props.gtk_cursor_blink = False
        # The whole stage is `.background`, the documented class of a window's own colours.
        self.window = Gtk.Window(decorated=False, default_width=1000, default_height=900)
        self.room = Gtk.Box(halign=Gtk.Align.START, valign=Gtk.Align.START)
        self.room.add_css_class("background")
        self.window.set_child(self.room)
        self.window.present()
        settle(self.window)

    def scheme(self, dark):
        if self.adw:
            schemes = self.adw.ColorScheme
            self.adw.StyleManager.get_default().set_color_scheme(schemes.FORCE_DARK if dark else schemes.FORCE_LIGHT)
        else:
            Gtk.Settings.get_default().props.gtk_application_prefer_dark_theme = dark

    def clear(self):
        while self.room.get_first_child() is not None:
            self.room.remove(self.room.get_first_child())


def active(window, inactive):
    if inactive:
        window.set_state_flags(BACKDROP, False)
    else:
        window.unset_state_flags(BACKDROP)


def frame_of(widget, inside):
    found = facts.bounds(widget, inside)
    return found["x"], found["y"], found["width"], found["height"]


def mount(stage, spec, states):
    """Puts the control on its stage. Gives the control and the widget to picture."""
    widget = spec.make(frozenset(states))
    if spec.width or spec.height:
        widget.set_size_request(spec.width or -1, spec.height or -1)
    if spec.stage == "inline":
        for side in ("start", "end", "top", "bottom"):
            getattr(widget, f"set_margin_{side}")(MARGIN)
        stage.room.append(widget)
        return widget, stage.room
    anchor = Gtk.Box()
    anchor.set_size_request(1, 1)
    stage.room.append(anchor)
    if spec.stage == "window":
        widget.present()
    else:
        widget.set_parent(anchor)
        widget.set_autohide(False)
        widget.set_has_arrow(False)
        widget.popup()
    return widget, widget


def unmount(stage, spec, widget):
    if spec.stage == "window":
        widget.destroy()
    elif spec.stage == "popover":
        widget.popdown()
        widget.unparent()
    stage.clear()


def rgba(text):
    color = Gdk.RGBA()
    color.parse(text)
    return color


def shoot(camera, stage, pictured, subject, path, ground=None):
    """One picture: the control with MARGIN around its frame, on the window or `ground`."""
    x, y, width, height = frame_of(subject, pictured)
    paper = Gtk.WidgetPaintable.new(pictured)
    # The size of a widget's paintable is that of its border box.
    layer = (paper, MARGIN - x, MARGIN - y, *frame_of(pictured, pictured)[2:])
    size = (width + 2 * MARGIN, height + 2 * MARGIN)
    if ground is None and pictured is stage.room:
        camera.picture([layer], *size, path)
        return
    # A popover or a window stands over the plain stage.
    camera.picture([ground or (Gtk.WidgetPaintable.new(stage.room), 0, 0, *size), layer], *size, path)


def draw_scene(camera, stage, spec, states, scene, out, case):
    dark, inactive = scene.startswith("dark"), scene.endswith("inactive")
    widget, pictured = mount(stage, spec, states)
    window = widget if spec.stage == "window" else stage.window
    try:
        settle(window)
        active(window, inactive)
        apply_input(spec.target(widget), states)
        settle(window)
        active(window, inactive)
        subject = spec.subject(widget)
        name = f"{out}/pictures/{case['id']}-{scene}"
        shoot(camera, stage, pictured, subject, f"{name}@{camera.scale}x.png")
        if camera.scale == 2 and not inactive:
            grounds(camera, stage, pictured, subject, name)
        x, y, width, height = frame_of(subject, subject)
        case["geometry"] = {"frame": {"width": width, "height": height}}
        case["parts"] = {"labels": facts.labels(subject), "nodes": facts.nodes(subject)}
        case["scenes"][scene] = {"colors": facts.colors(subject)}
        case["minimum"] = natural(subject)
    finally:
        unmount(stage, spec, widget)


def natural(widget):
    """The minimum and natural size GTK measures, width first."""
    measured = [widget.measure(way, -1) for way in (Gtk.Orientation.HORIZONTAL, Gtk.Orientation.VERTICAL)]
    return [[one.minimum, one.natural] for one in measured]


def grounds(camera, stage, pictured, subject, name):
    """The control over black and over white, without the window's own colour."""
    stage.room.remove_css_class("background")
    settle(stage.window, 2)
    for ground, color in PLAIN.items():
        shoot(camera, stage, pictured, subject, f"{name}-on-{ground}@2x.png", rgba(color))
    stage.room.add_css_class("background")
    settle(stage.window, 2)


def describe(spec, states):
    case = {"id": spec.case_id(states), "kind": spec.kind, "source": spec.source, "states": list(states)}
    for key in ("variant", "numbers", "texts", "content"):
        if getattr(spec, key) is not None:
            case[key] = getattr(spec, key)
    return {**case, "scenes": {}}


def system(stage, theme, scale):
    settings = Gtk.Settings.get_default().props
    found = {
        "os": platform.freedesktop_os_release()["PRETTY_NAME"],
        "gtk": f"{Gtk.get_major_version()}.{Gtk.get_minor_version()}.{Gtk.get_micro_version()}",
        "pango": Pango.version_string(),
        "theme": theme,
        "font": settings.gtk_font_name,
        "dpi": settings.gtk_xft_dpi / 1024,
        "scale": scale,
        "scaleFactor": stage.window.get_scale_factor(),
        "renderer": "Gsk.CairoRenderer",
    }
    if stage.adw:
        adw = stage.adw
        found["libadwaita"] = f"{adw.get_major_version()}.{adw.get_minor_version()}.{adw.get_micro_version()}"
        manager = adw.StyleManager.get_default()
        if hasattr(manager, "get_accent_color"):
            found["accentColor"] = manager.get_accent_color().value_nick
    return found


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("out")
    parser.add_argument("--scale", type=int, default=1)
    parser.add_argument("--theme", default="libadwaita", choices=["libadwaita", "gtk"])
    parser.add_argument("--only", default="")
    options = parser.parse_args()
    os.makedirs(f"{options.out}/pictures", exist_ok=True)
    Gtk.init()
    stage, camera = Stage(options.theme), Camera(options.scale)
    only = set(filter(None, options.only.split(",")))
    chosen = [one for one in cases.SPECS if not only or one.kind in only]
    found = {one.case_id(states): describe(one, states) for one in chosen for states in one.states}
    failed = {}
    for scene in ("light", "dark", "light-inactive", "dark-inactive"):
        stage.scheme(scene.startswith("dark"))
        for spec in chosen:
            for states in spec.states:
                case = found[spec.case_id(states)]
                try:
                    draw_scene(camera, stage, spec, states, scene, options.out, case)
                except Exception as error:  # noqa: BLE001 - reported, and the run fails at the end
                    failed[f"{case['id']} {scene}"] = repr(error)
    document = {"system": system(stage, options.theme, options.scale), "cases": found}
    with open(f"{options.out}/facts-{options.scale}.json", "w") as file:
        json.dump(document, file)
    print(f"gtk host: {len(found)} cases at {options.scale}x, {len(failed)} failed")
    for name, reason in failed.items():
        print(f"  {name}: {reason}")
    raise SystemExit(1 if failed else 0)


if __name__ == "__main__":
    main()
