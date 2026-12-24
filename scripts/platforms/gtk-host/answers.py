"""Answers single questions about GTK's layout and text that no control shows by itself.

    answers.py OUT libadwaita|gtk

Writes OUT/answers.json: the default of each setting under test, and an answer or an error for
each question of `places`, `lettering` and `cells`. Every question starts from the same settings.
"""
import ctypes
import json
import os
import sys

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gsk", "4.0")
from gi.repository import Gtk  # noqa: E402

import cells  # noqa: E402
import lettering  # noqa: E402
import places  # noqa: E402
from capture import settle  # noqa: E402
from host import Stage  # noqa: E402
from motion import Eye  # noqa: E402

SETTINGS = ("gtk_cursor_aspect_ratio", "gtk_font_rendering", "gtk_hint_font_metrics", "gtk_xft_hinting", "gtk_xft_hintstyle",
            "gtk_xft_antialias", "gtk_xft_dpi", "gtk_font_name")


def give_keyboard(window):
    """Gives a window the keyboard as a window manager would: the X server of the host has none,
    and a field without the keyboard shows no cursor. Answers whether GTK took it."""
    gi.require_version("GdkX11", "4.0")
    from gi.repository import GdkX11  # noqa: F401 - it adds `get_xid` to the surface

    library = ctypes.CDLL("libX11.so.6")
    library.XOpenDisplay.restype = ctypes.c_void_p
    display = ctypes.c_void_p(library.XOpenDisplay(None))
    revert_to_parent, now = 2, 0
    library.XSetInputFocus(display, ctypes.c_ulong(window.get_surface().get_xid()), revert_to_parent, ctypes.c_ulong(now))
    library.XSync(display, 0)
    settle(window)
    return window.is_active()


def ask(stage, before, question, given):
    props = Gtk.Settings.get_default().props
    try:
        return question(stage, *given)
    except Exception as error:  # noqa: BLE001 - one question must not end the others
        return {"error": f"{type(error).__name__}: {error}"}
    finally:
        stage.clear()
        for name, value in before.items():
            setattr(props, name, value)


def main():
    out, theme = sys.argv[1:3]
    os.makedirs(out, exist_ok=True)
    Gtk.init()
    stage, eye = Stage(theme), Eye()
    stage.scheme(False)
    props = Gtk.Settings.get_default().props
    before = {name: getattr(props, name) for name in SETTINGS}
    version = [Gtk.get_major_version(), Gtk.get_minor_version(), Gtk.get_micro_version()]
    found = {"gtk": version, "active": give_keyboard(stage.window), "defaults": {name: getattr(value, "value_nick", value) for name, value in before.items()}, "answers": {}}
    for name, question, given in places.cases():
        found["answers"][name] = ask(stage, before, question, given)
    for name, question, given in (*lettering.cases(), *cells.cases()):
        found["answers"][name] = ask(stage, before, question, (eye, *given))
    eye.renderer.unrealize()
    with open(f"{out}/answers.json", "w") as file:
        json.dump(found, file)
    wrong = {name: one["error"] for name, one in found["answers"].items() if "error" in one}
    print("gtk answers:", len(found["answers"]), "keyboard:", found["active"], "errors:", json.dumps(wrong))


if __name__ == "__main__":
    main()
