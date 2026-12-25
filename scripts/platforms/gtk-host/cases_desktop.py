"""Dialogs and controls whose content the desktop gives: files, printers, fonts, a film and emoji.
Everything that would differ from one machine to the next is made here, in the folder of the user
that the host has for itself. Only the public GTK 4 API is used."""
import os

from gi.repository import Gio, GLib, Gtk

from cases_buttons import dress
from cases_lists import WIDTH
from spec import Spec, piece, text

SECOND = 1_000_000
# The time that every file of the host was changed: noon on the first day of 2026.
CHANGED = 1_767_268_800


def files():
    """A folder with another folder and two files in it."""
    folder = os.path.join(GLib.get_home_dir(), "host-files")
    os.makedirs(os.path.join(folder, "Alpha"), exist_ok=True)
    for name, size in (("Beta.txt", 2000), ("Gamma.txt", 40)):
        path = os.path.join(folder, name)
        with open(path, "w") as file:
            file.write("x" * size)
        os.utime(path, (CHANGED, CHANGED))
    os.utime(os.path.join(folder, "Alpha"), (CHANGED, CHANGED))
    return Gio.File.new_for_path(folder)


def in_folder(chooser):
    chooser.set_current_folder(files())
    return chooser


def file_dialog(action, accept):
    def made(_states):
        one = Gtk.FileChooserDialog(title="Title", action=action)
        one.add_button("Cancel", Gtk.ResponseType.CANCEL)
        one.add_button(accept, Gtk.ResponseType.ACCEPT)
        return in_folder(one)

    return made


def dialog(header):
    """A dialog with a text and two buttons, below it or in its header."""

    def made(_states):
        one = Gtk.Dialog(title="Title", use_header_bar=header)
        one.add_button("Cancel", Gtk.ResponseType.CANCEL)
        one.add_button("Accept", Gtk.ResponseType.ACCEPT)
        one.get_content_area().append(Gtk.Label(label="Text"))
        return one

    return made


def wizard(kind):
    """The first of three pages, or one that is the last."""

    def made(_states):
        one = Gtk.Assistant(title="Title", default_width=480, default_height=240)
        kinds = [Gtk.AssistantPageType.INTRO, Gtk.AssistantPageType.CONTENT, Gtk.AssistantPageType.CONFIRM]
        for at, name in enumerate(("One", "Two", "Three")):
            page = Gtk.Label(label=f"Page {name}")
            one.append_page(page)
            one.set_page_title(page, name)
            one.set_page_type(page, kinds[at])
            one.set_page_complete(page, True)
        one.set_current_page(("first", "middle", "last").index(kind))
        return one

    return made


class Film(Gtk.MediaStream):
    """A stream of a minute and a half that stands still at its place."""

    __gtype_name__ = "HostFilm"

    def __init__(self, at, has_audio=True):
        super().__init__()
        self.stream_prepared(has_audio, True, True, 90 * SECOND)
        self.update(at * SECOND)

    def do_play(self):
        return True

    def do_pause(self):
        pass

    def do_seek(self, _timestamp):
        self.seek_failed()


PAGES = [text(name, "pages") for name in ("One", "Two", "Three")]
OPEN, SAVE = Gtk.FileChooserAction.OPEN, Gtk.FileChooserAction.SAVE


def printing():
    """The dialogs for printing, which the library has on Unix alone."""
    if hasattr(Gtk, "PrintUnixDialog"):
        yield Spec("print-dialog", "Gtk.PrintUnixDialog", lambda _: Gtk.PrintUnixDialog(title="Print"), stage="window", alone=True)
    if hasattr(Gtk, "PageSetupUnixDialog"):
        yield Spec("page-setup-dialog", "Gtk.PageSetupUnixDialog", lambda _: Gtk.PageSetupUnixDialog(title="Page Setup"), stage="window", alone=True)


DESKTOP = [
    Spec("dialog", "Gtk.Dialog", dialog(0), stage="window", content=[text("Title", "title"), text("Text", "content"), *(piece("dialog-action", text(name, "label"), slot="actions") for name in ("Cancel", "Accept"))]),
    Spec("dialog", "Gtk.Dialog:use-header-bar", dialog(1), name="header", stage="window", numbers={"header": 1},
         content=[text("Title", "title"), text("Text", "content"), *(piece("dialog-action", text(name, "label"), slot="actions") for name in ("Cancel", "Accept"))]),
    *[Spec("wizard-dialog", f"Gtk.Assistant, {kind} page", wizard(kind), name=None if kind == "first" else kind, stage="window", numbers={"page": at},
           content=[text("Title", "title"), *PAGES, text(f"Page {('One', 'Two', 'Three')[at]}", "content")]) for at, kind in enumerate(("first", "middle", "last"))],
    Spec("font-button", "Gtk.FontButton:font", lambda states: dress(Gtk.FontButton(font="Adwaita Sans 11"), states), states=[(), ("hovered",), ("pressed",), ("focused",), ("disabled",)],
         content=[text("Adwaita Sans", "label"), text("11", "size")]),
    Spec("font-button", "Gtk.FontDialogButton", lambda states: dress(Gtk.FontDialogButton(dialog=Gtk.FontDialog()), states), name="dialog", states=[(), ("disabled",)], content=[text("Adwaita Sans", "label"), text("11", "size")]),
    Spec("media-controls", "Gtk.MediaControls, no stream", lambda _: Gtk.MediaControls(), name="empty", width=WIDTH, numbers={"empty": 1}),
    *[Spec("media-controls", "Gtk.MediaControls:media-stream", lambda _, at=at: Gtk.MediaControls(media_stream=Film(at)), name=f"at-{at}", width=WIDTH, numbers={"value": at / 90},
           content=[text(f"0:{at:02d}", "elapsed"), text("1:30", "duration")]) for at in (0, 30)],
    Spec("video-player", "Gtk.Video, no file", lambda _: Gtk.Video(), width=WIDTH, height=160),
    Spec("file-picker", "Gtk.FileChooserDialog", file_dialog(OPEN, "Open"), stage="window", alone=True, content=[text("Title", "title")]),
    Spec("file-picker", "Gtk.FileChooserDialog:action, save", file_dialog(SAVE, "Save"), name="save", stage="window", alone=True, content=[text("Title", "title")]),
    Spec("file-picker", "Gtk.FileChooserWidget", lambda _: in_folder(Gtk.FileChooserWidget(action=OPEN)), name="widget", width=640, height=300, alone=True),
    Spec("emoji-picker", "Gtk.EmojiChooser", lambda _: Gtk.EmojiChooser(), stage="popover", alone=True),
    *printing(),
]
