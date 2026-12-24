"""The GTK 4 reference host: draws standard controls offscreen and writes pictures and facts.

    host.py OUT --scale 1|2 [--theme libadwaita|gtk] [--only kind,kind] [--share I/N]
    host.py OUT --scale 1|2 [--theme libadwaita|gtk] --case ID --scene SCENE

It uses the public GTK 4 and libadwaita API through GObject introspection and needs an X or
Wayland display, such as Xvfb. Light and dark come from the public colour scheme API, and the
`inactive` scenes from the `backdrop` state that a window without the focus has.
"""
import argparse
import json
import os
import platform
import subprocess
import sys

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gsk", "4.0")
from gi.repository import Gdk, Gio, Gtk, Pango  # noqa: E402

from capture import MARGIN, Camera, settle  # noqa: E402
import cases  # noqa: E402
import facts  # noqa: E402
import icons  # noqa: E402
from spec import apply_input  # noqa: E402

SCENES = ("light", "dark", "light-inactive", "dark-inactive")
BACKDROP = Gtk.StateFlags.BACKDROP
# A control over black and over white gives the opacity of what it paints.
PLAIN = {"black": "#000000", "white": "#ffffff"}


# GNOME's own interface font. A distribution's defaults name another font and accent.
FONT = "Adwaita Sans 11"


def gnome_defaults():
    """The accent of libadwaita's documentation, through the desktop's setting for it. The
    settings live in memory (GSETTINGS_BACKEND) and last as long as the process."""
    name = "org.gnome.desktop.interface"
    if Gio.SettingsSchemaSource.get_default().lookup(name, True) is None:
        raise RuntimeError("gsettings-desktop-schemas is missing, so the accent is the distribution's")
    Gio.Settings.new(name).set_string("accent-color", "blue")


class Stage:
    """The window the controls stand in, in one colour scheme at a time."""

    def __init__(self, theme):
        self.adw = None
        gnome_defaults()
        if theme == "libadwaita":
            gi.require_version("Adw", "1")
            from gi.repository import Adw

            Adw.init()
            self.adw = Adw
        settings = Gtk.Settings.get_default()
        settings.props.gtk_enable_animations = False
        settings.props.gtk_cursor_blink = False
        settings.props.gtk_font_name = FONT
        # The whole stage is `.background`, the documented class of a window's own colours.
        self.window = Gtk.Window(decorated=False, default_width=1000, default_height=900)
        self.room = Gtk.Box(halign=Gtk.Align.START, valign=Gtk.Align.START)
        # An empty sheet in the same colours goes below every picture.
        self.sheet = Gtk.Box()
        self.sheet.set_size_request(1, 1)
        whole = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        for part in (self.room, self.sheet):
            part.add_css_class("background")
            whole.append(part)
        self.window.set_child(whole)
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
    # Only a control that moves needs the clock: without it GTK draws no spinner.
    Gtk.Settings.get_default().props.gtk_enable_animations = spec.limit is not None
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
    camera.picture([ground or (Gtk.WidgetPaintable.new(stage.sheet), 0, 0, *size), layer], *size, path)


def draw_scene(camera, stage, spec, states, scene, out, case):
    dark, inactive = scene.startswith("dark"), scene.endswith("inactive")
    widget, pictured = mount(stage, spec, states)
    window = widget if spec.stage == "window" else stage.window
    try:
        settle(window)
        active(window, inactive)
        apply_input(spec.target(widget), states)
        settle(window, 60 if spec.limit else 3)
        active(window, inactive)
        shown = widget
        if spec.opens:
            shown = pictured = spec.opens(widget)
            settle(window, 30)
            active(shown, inactive)
        subject = spec.subject(shown)
        name = f"{out}/pictures/{case['id']}-{scene}"
        shoot(camera, stage, pictured, subject, f"{name}@{camera.scale}x.png")
        if camera.scale == 2 and not inactive:
            grounds(camera, stage, pictured, subject, name)
        x, y, width, height = frame_of(subject, subject)
        case["geometry"] = {"frame": {"width": width, "height": height}, **({"opened": facts.opened_place(subject, shown, shown.get_ancestor(Gtk.ComboBox) or widget)} if spec.opens and isinstance(shown, Gtk.Native) else {})}
        case["parts"] = {"labels": facts.labels(subject), "nodes": facts.nodes(subject)}
        case["scenes"][scene] = {"colors": facts.colors(subject)}
    finally:
        unmount(stage, spec, widget)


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
    for key in ("variant", "numbers", "texts", "content", "style"):
        if getattr(spec, key) is not None:
            case[key] = getattr(spec, key)
    if spec.limit:
        case["captureLimit"] = spec.limit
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


def save_facts(path, about, found):
    """Replaces the file in one step, so that a copy of it is always whole."""
    with open(f"{path}.part", "w") as file:
        json.dump({"system": about, "cases": found}, file)
    os.replace(f"{path}.part", path)


def draw_alone(options, name, scene, case):
    """Draws one scene in a process of its own, which prints what it found."""
    command = [sys.executable, __file__, options.out, "--scale", str(options.scale), "--theme", options.theme, "--list", options.list, "--case", name, "--scene", scene]
    done = subprocess.run(command, capture_output=True, text=True, check=False)
    if done.returncode:
        raise RuntimeError(done.stderr[-400:])
    drawn = json.loads(done.stdout)
    case["scenes"].update(drawn.pop("scenes"))
    case.update(geometry=drawn["geometry"], parts=drawn["parts"])


def draw_all(camera, stage, options, chosen, save):
    """The cases by name, and the scenes that failed with the reason. `save` gets the cases
    after each picture, so that a run that is cut off keeps what it drew."""
    found = {one.case_id(states): describe(one, states) for one in chosen for states in one.states}
    failed = {}
    for scene in SCENES:
        stage.scheme(scene.startswith("dark"))
        for spec in chosen:
            for states in spec.states:
                name = spec.case_id(states)
                try:
                    if spec.alone:
                        draw_alone(options, name, scene, found[name])
                    else:
                        draw_scene(camera, stage, spec, states, scene, options.out, found[name])
                except Exception as error:  # noqa: BLE001 - reported, and the run fails at the end
                    failed[f"{name} {scene}"] = repr(error)
                save(found)
    return found, failed


def draw_one(camera, stage, options):
    """Draws the scene of `--case` and `--scene`, and prints the case."""
    spec, states = next((one, states) for one in cases.LISTED[options.list] for states in one.states if one.case_id(states) == options.case)
    case = describe(spec, states)
    stage.scheme(options.scene.startswith("dark"))
    draw_scene(camera, stage, spec, states, options.scene, options.out, case)
    camera.renderer.unrealize()
    print(json.dumps(case))


def read_options():
    parser = argparse.ArgumentParser()
    parser.add_argument("out")
    parser.add_argument("--scale", type=int, default=1)
    parser.add_argument("--theme", default="libadwaita", choices=["libadwaita", "gtk"])
    parser.add_argument("--list", default="controls", choices=list(cases.LISTED))
    parser.add_argument("--only", default="")
    parser.add_argument("--share", default="0/1", help="draw every nth case, counted from the first number")
    parser.add_argument("--case", help="draw one case only")
    parser.add_argument("--scene", choices=SCENES)
    return parser.parse_args()


def main():
    options = read_options()
    os.makedirs(f"{options.out}/pictures", exist_ok=True)
    Gtk.init()
    icons.install()
    stage, camera = Stage(options.theme), Camera(options.scale)
    if options.case:
        draw_one(camera, stage, options)
        return
    only = set(filter(None, options.only.split(",")))
    share, shares = map(int, options.share.split("/"))
    chosen = [one for one in cases.LISTED[options.list] if not only or one.kind in only][share::shares]
    about = system(stage, options.theme, options.scale)
    path = f"{options.out}/facts-{options.scale}-{share}.json"
    found, failed = draw_all(camera, stage, options, chosen, lambda cases: save_facts(path, about, cases))
    camera.renderer.unrealize()
    print(f"gtk host: {len(found)} cases at {options.scale}x, {len(failed)} failed")
    for name, reason in failed.items():
        print(f"  {name}: {reason}")
    raise SystemExit(1 if failed else 0)


if __name__ == "__main__":
    main()
