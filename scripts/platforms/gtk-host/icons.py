"""The host's own icon: a solid square in the text colour. It stands where an app puts an
icon, so that a comparison sees where the icon goes and which colour it takes, not a drawing."""
import os
import tempfile

from gi.repository import Gdk, Gtk

BLOCK = "host-block-symbolic"
SIZE = 16


def install():
    root = tempfile.mkdtemp(prefix="gtk-host-icons")
    folder = os.path.join(root, "hicolor", "scalable", "actions")
    os.makedirs(folder)
    with open(os.path.join(folder, f"{BLOCK}.svg"), "w") as file:
        file.write(f'<svg xmlns="http://www.w3.org/2000/svg" width="{SIZE}" height="{SIZE}"><path d="M0 0h{SIZE}v{SIZE}H0z"/></svg>')
    Gtk.IconTheme.get_for_display(Gdk.Display.get_default()).add_search_path(root)
