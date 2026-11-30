"""Capture an authored GtkBox or a new GtkBox driven by the lowered fields."""
import json
import os
from pathlib import Path
import sys
import time

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent / 'gtk-grid-native'))
from probe import import_gtk, gtk_version, snapshot_window

Gdk, GLib, Gtk = import_gtk()
Gtk.init()
phase = sys.argv[1]
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
scale = int(os.environ['GDK_SCALE'])
version = gtk_version(Gtk)['version']
assert version == '4.24.1', version
css = Gtk.CssProvider()
css.load_from_string('window,box {background:white;} #first {background:red;} #second {background:blue;}')
Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), css, Gtk.STYLE_PROVIDER_PRIORITY_USER)

for width, height in [(390, 844), (1440, 920)]:
    case = out / f'{width}-{scale}'
    case.mkdir(exist_ok=True)
    modes = ['source'] if phase == 'extract' else ['target', 'repeat', 'no-spacing', 'no-top-margin']
    for mode in modes:
        builder = Gtk.Builder.new_from_file(str(here / 'source.ui'))
        authored = builder.get_object('stack')
        assert authored.get_orientation() == Gtk.Orientation.VERTICAL
        ids = []
        child = authored.get_first_child()
        while child:
            ids.append(child.get_name())
            child = child.get_next_sibling()
        if mode == 'source':
            box = authored
            values = {'children': ids, 'spacing': box.get_spacing()}
            (case / 'read.json').write_text(json.dumps({'operation':'Gtk.Box.vertical','values':values}))
        else:
            target = json.loads((case / 'lowered.json').read_text())['target']
            assert target['operation'] == 'box-allocate'
            fields = target['fields']
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=fields['spacing'])
            for name in fields['children']:
                child = builder.get_object(name)
                authored.remove(child)
                box.append(child)
            if mode == 'no-spacing':
                box.set_spacing(0)
            if mode == 'no-top-margin':
                builder.get_object('second').set_margin_top(0)
        window = Gtk.Window(decorated=False, resizable=False)
        window.set_default_size(width,height)
        window.set_child(box)
        window.present()
        ctx = GLib.MainContext.default()
        deadline = time.monotonic() + 4
        while builder.get_object('second').get_height() <= 0 and time.monotonic() < deadline:
            ctx.iteration(False)
            time.sleep(.003)
        assert window.get_scale_factor() == scale
        bounds = {}
        for name in ids:
            ok, r = builder.get_object(name).compute_bounds(window)
            assert ok
            bounds[name] = [r.get_x(),r.get_y(),r.get_width(),r.get_height()]
        snap = snapshot_window(window, str(case / f'{mode}.png'))
        assert [snap['width'],snap['height']] == [width*scale,height*scale]
        record = {'gtk':version,'bounds':bounds,'capture':snap}
        (case / f'{mode}.json').write_text(json.dumps(record))
        window.destroy()
