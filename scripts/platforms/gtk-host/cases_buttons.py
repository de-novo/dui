"""Buttons and the controls that look like one."""
from gi.repository import Gdk, Gio, Gtk

from icons import BLOCK as ICON
from icons import SIZE
from spec import Spec, find

PRESSABLE = [(), ("hovered",), ("pressed",), ("focused",), ("disabled",)]
VARIANTS = {"suggested": "suggested-action", "destructive": "destructive-action", "flat": "flat"}


def dress(widget, states, classes=()):
    """The states of a button that are properties."""
    widget.set_sensitive("disabled" not in states)
    for name in classes:
        widget.add_css_class(name)
    return widget


def button(states, **more):
    classes = more.pop("classes", ())
    return dress(Gtk.Button(**more), states, classes)


def toggle(states, **more):
    return dress(Gtk.ToggleButton(active="checked" in states, **more), states)


def menu_button(states, **more):
    return dress(Gtk.MenuButton(menu_model=Gio.Menu(), **more), states)


def link(states):
    return dress(Gtk.LinkButton(uri="https://example.org", label="Link", visited="visited" in states), states)


def color_button(states):
    color = Gdk.RGBA()
    color.parse("#1e90ff")
    return dress(Gtk.ColorDialogButton(dialog=Gtk.ColorDialog(), rgba=color), states)


def variant(name):
    return Spec("button", f"Gtk.Button .{VARIANTS[name]}", lambda states: button(states, label="Button", classes=[VARIANTS[name]]),
                variant=name, states=PRESSABLE, texts={"title": "Button"})


BLOCK = [{"block": SIZE, "slot": "icon"}]

BUTTONS = [
    Spec("button", "Gtk.Button", lambda states: button(states, label="Button"), states=PRESSABLE, texts={"title": "Button"}),
    *[variant(name) for name in VARIANTS],
    Spec("icon-button", "Gtk.Button:icon-name", lambda states: button(states, icon_name=ICON), states=PRESSABLE, content=BLOCK),
    Spec("toggle-button", "Gtk.ToggleButton", lambda states: toggle(states, label="Toggle"), texts={"title": "Toggle"},
         states=[*PRESSABLE, ("checked",), ("checked", "hovered"), ("checked", "pressed"), ("checked", "disabled")]),
    Spec("menu-button", "Gtk.MenuButton:label", lambda states: menu_button(states, label="Menu"), texts={"title": "Menu"},
         states=PRESSABLE, target=find("button"), subject=find("button")),
    Spec("menu-button", "Gtk.MenuButton:icon-name", lambda states: menu_button(states, icon_name=ICON), name="icon",
         content=BLOCK, target=find("button"), subject=find("button")),
    Spec("link", "Gtk.LinkButton", link, states=PRESSABLE, texts={"title": "Link"}),
    Spec("link", "Gtk.LinkButton:visited", lambda states: link({*states, "visited"}), name="visited", texts={"title": "Link"},
         numbers={"visited": 1}),
    Spec("color-button", "Gtk.ColorDialogButton", color_button, states=[(), ("hovered",), ("disabled",)], target=find("button")),
    Spec("volume-button", "Gtk.ScaleButton", lambda states: dress(Gtk.ScaleButton(icons=[ICON]), states), content=BLOCK,
         states=[(), ("hovered",), ("disabled",)], target=find("button")),
    Spec("drop-down-list", "Gtk.DropDown", lambda states: dress(Gtk.DropDown.new_from_strings(["Option"]), states),
         states=PRESSABLE, texts={"string": "Option"}, target=find("button")),
]
