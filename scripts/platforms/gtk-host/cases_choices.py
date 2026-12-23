"""Switches, check buttons, radio buttons and segmented choices."""
from gi.repository import Gtk

from cases_buttons import dress
from spec import Spec, find

ON_OFF = [(), ("hovered",), ("pressed",), ("focused",), ("disabled",),
          ("checked",), ("checked", "hovered"), ("checked", "pressed"), ("checked", "focused"), ("checked", "disabled")]
MIXED = [("mixed",), ("mixed", "disabled")]


def switch(states):
    return dress(Gtk.Switch(active="checked" in states, state="checked" in states), states)


def check(states):
    return dress(Gtk.CheckButton(label="Check", active="checked" in states, inconsistent="mixed" in states), states)


def radio(states):
    button = Gtk.CheckButton(label="Radio", active="checked" in states)
    button.other = Gtk.CheckButton()  # Keeps the group alive with the button.
    button.set_group(button.other)
    if "checked" in states:
        button.set_active(True)
    return dress(button, states)


def switcher(states, attention=False):
    stack = Gtk.Stack()
    for name in ("One", "Two", "Three"):
        stack.add_titled(Gtk.Label(label=name), name, name)
    if attention:
        stack.get_page(stack.get_child_by_name("Two")).set_needs_attention(True)
    widget = Gtk.StackSwitcher(stack=stack)
    widget.stack = stack
    return dress(widget, states)


CHOICES = [
    Spec("switch", "Gtk.Switch", switch, states=ON_OFF),
    Spec("checkbox", "Gtk.CheckButton", check, states=[*ON_OFF, *MIXED], texts={"title": "Check"}),
    Spec("radio-button", "Gtk.CheckButton:group", radio, states=ON_OFF, texts={"title": "Radio"}),
    Spec("segmented-control", "Gtk.StackSwitcher", switcher, states=[(), ("disabled",)],
         texts={"segments": ["One", "Two", "Three"]}, numbers={"index": 0}),
    Spec("segmented-control", "Gtk.StackPage:needs-attention", lambda states: switcher(states, True), name="attention",
         texts={"segments": ["One", "Two", "Three"]}, numbers={"index": 0, "attention": 1}),
    Spec("segmented-control", "Gtk.StackSwitcher, the second pointed at", switcher, name="second", states=[("hovered",)],
         texts={"segments": ["One", "Two", "Three"]}, numbers={"index": 0, "hovered": 1}, target=find("button", 1)),
]
