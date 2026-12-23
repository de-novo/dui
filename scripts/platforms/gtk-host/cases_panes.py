"""Bars, pages, panes, labels and dialogs."""
from gi.repository import Gdk, Gtk

from cases_buttons import dress
from cases_choices import switcher
from icons import BLOCK as ICON
from icons import SIZE
from spec import Spec, piece, text

WIDTH = 320


def header_bar(states, subtitle=False):
    bar = Gtk.HeaderBar(show_title_buttons=False)
    bar.set_title_widget(Gtk.Label(label="Title", css_classes=["title"]))
    return dress(bar, states)


def controls(states):
    return dress(Gtk.WindowControls(side=Gtk.PackType.END, decoration_layout=":minimize,maximize,close"), states)


def action_bar(states):
    bar = Gtk.ActionBar()
    bar.pack_start(Gtk.Button(label="Button"))
    return dress(bar, states)


def notebook(states):
    pages = Gtk.Notebook()
    for name in ("One", "Two"):
        content = Gtk.Box()
        content.set_size_request(-1, 40)
        pages.append_page(content, Gtk.Label(label=name))
    return dress(pages, states)


def sidebar(states):
    source = switcher(states)
    widget = Gtk.StackSidebar(stack=source.stack)
    widget.source = source
    return widget


def frame(states):
    box = Gtk.Frame(label="Title")
    # A label right inside a frame gets the margin of the title, which another widget does not.
    inside = Gtk.Box()
    inside.append(Gtk.Label(label="Content"))
    box.set_child(inside)
    return dress(box, states)


def expander(states):
    widget = Gtk.Expander(label="Title", expanded="expanded" in states)
    widget.set_child(Gtk.Label(label="Content", xalign=0))
    return dress(widget, states)


def info_bar(states, kind):
    bar = Gtk.InfoBar(message_type=kind, show_close_button=True)
    bar.add_child(Gtk.Label(label="Message"))
    return dress(bar, states)


def status_bar(states):
    bar = Gtk.Statusbar()
    bar.push(bar.get_context_id("host"), "Status")
    return dress(bar, states)


def inscription(overflow):
    return Gtk.Inscription(text="A text that is longer than its room", text_overflow=overflow, xalign=0)


def cut(overflow):
    """The style that the converter gives an inscription with this `text-overflow`."""
    style = {"overflowX": "hidden", "overflowY": "hidden", "whiteSpace": "nowrap"}
    return {**style, "inlineTruncation": "clip"} if overflow == "clip" else {**style, "inlineTruncation": "ellipsis", "truncationPosition": overflow}


def message(kind):
    return Gtk.MessageDialog(message_type=kind, text="Title", secondary_text="Text", buttons=Gtk.ButtonsType.OK_CANCEL)


def color_chooser(text, editor=False):
    color = Gdk.RGBA()
    color.parse(text)
    return Gtk.ColorChooserWidget(rgba=color, show_editor=editor, use_alpha=False)


TYPES = {"info": Gtk.MessageType.INFO, "warning": Gtk.MessageType.WARNING, "question": Gtk.MessageType.QUESTION,
         "error": Gtk.MessageType.ERROR, "other": Gtk.MessageType.OTHER}
OVERFLOWS = {"clip": Gtk.InscriptionOverflow.CLIP, "start": Gtk.InscriptionOverflow.ELLIPSIZE_START,
             "middle": Gtk.InscriptionOverflow.ELLIPSIZE_MIDDLE, "end": Gtk.InscriptionOverflow.ELLIPSIZE_END}
# A dark and a light color of the chooser's palette, and one that is not in it.
COLORS = {"palette": "#3584e4", "light": "#f9f06b", "custom": "#123456"}
# Colors for the editor: of a blue and a red hue, and a gray, which has no hue.
EDITED = {"dark": "#123456", "red": "#c01c28", "gray": "#c0c0c0"}

PANES = [
    Spec("title-bar", "Gtk.HeaderBar", header_bar, texts={"heading": "Title"}, width=WIDTH),
    Spec("window-controls", "Gtk.WindowControls", controls),
    Spec("toolbar", "Gtk.ActionBar", action_bar, content=[piece("button", text("Button", "label"))], width=WIDTH),
    Spec("page", "Gtk.Notebook", notebook, content=[
        piece("tab-strip", piece("tab", text("One", "label"), states=["selected"]), piece("tab", text("Two", "label")), slot="tab-bar")], width=WIDTH),
    Spec("navigation-sidebar", "Gtk.StackSidebar", sidebar, content=[
        piece("navigation-sidebar-item", text("One", "label"), states=["selected"]),
        piece("navigation-sidebar-item", text("Two", "label")), piece("navigation-sidebar-item", text("Three", "label"))], width=160, height=160),
    Spec("group-box", "Gtk.Frame", frame, texts={"title": "Title", "content": "Content"}, width=WIDTH),
    Spec("expander", "Gtk.Expander", expander, states=[(), ("expanded",), ("disabled",)], texts={"heading": "Title", "content": "Content"}, width=WIDTH),
    *[Spec("message-bar", f"Gtk.InfoBar {name}", lambda states, kind=kind: info_bar(states, kind), variant=name,
           texts={"content": "Message"}, width=WIDTH) for name, kind in TYPES.items()],
    Spec("status-bar", "Gtk.Statusbar", status_bar, texts={"string": "Status"}, width=WIDTH),
    Spec("divider", "Gtk.Separator", lambda states: Gtk.Separator(orientation=Gtk.Orientation.HORIZONTAL), width=WIDTH),
    Spec("divider", "Gtk.Separator:orientation", lambda states: Gtk.Separator(orientation=Gtk.Orientation.VERTICAL), variant="vertical", height=40),
    Spec("text-label", "Gtk.Label", lambda states: dress(Gtk.Label(label="Label"), states), states=[(), ("disabled",)], texts={"string": "Label"}),
    *[Spec("text-label", "Gtk.Inscription:text-overflow", lambda _, overflow=overflow: inscription(overflow), name=f"overflow-{name}", style=cut(name),
           texts={"string": "A text that is longer than its room"}, width=120) for name, overflow in OVERFLOWS.items()],
    Spec("icon", "Gtk.Image", lambda states: dress(Gtk.Image(icon_name=ICON), states), states=[(), ("disabled",)], content=[{"block": SIZE}]),
    *[Spec("alert-dialog", "Gtk.MessageDialog:message-type", lambda _, kind=kind: message(kind), variant=name, stage="window",
           texts={"heading": "Title", "detail": "Text"}, content=[
               piece("dialog-action", text(name, "label"), slot="actions") for name in ("Cancel", "OK")])
      for name, kind in TYPES.items()],
    *[Spec("color-picker", "Gtk.ColorChooser:rgba", lambda _, color=color: color_chooser(color), name=name, texts={"color": color}, alone=True)
      for name, color in COLORS.items()],
    *[Spec("color-picker", "Gtk.ColorChooserWidget:show-editor", lambda _, color=color: color_chooser(color, True), variant="editor", name=name, texts={"color": color}, alone=True)
      for name, color in EDITED.items()],
]
