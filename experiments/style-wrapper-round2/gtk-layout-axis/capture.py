#!/usr/bin/env python3
"""Capture an authored GtkBox or independently realize lowered layout.axis plans.

Opt-in GTK 4.24.1 experiment. Pure extraction/realization helpers are importable without GTK.
"""

import gzip
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
VIEWPORTS = ((390, 844), (1440, 920))
PINNED_GTK_VERSION = "4.24.1"
EXTRACT_MODES = ("source", "homogeneous-source")
REALIZE_MODES = (
    "target",
    "repeat",
    "flipped",
    "homogeneous-dropped",
    "homogeneous-replayed",
)


def load_authored(path=None):
    target = Path(path) if path is not None else HERE / "authored.json"
    data = json.loads(target.read_text(encoding="utf-8"))
    if data.get("axis") not in ("horizontal", "vertical"):
        raise ValueError(f"invalid authored axis: {data.get('axis')!r}")
    spacing = data.get("spacing")
    if not isinstance(spacing, int) or isinstance(spacing, bool) or spacing < 0:
        raise ValueError(f"invalid authored spacing: {spacing!r}")
    children = data.get("children")
    if not isinstance(children, list) or len(children) < 2:
        raise ValueError("authored.json must declare at least two children")
    ids = [child["id"] for child in children]
    colors = [child["color"].lower() for child in children]
    widths = {int(child["width"]) for child in children}
    if len(set(ids)) != len(ids):
        raise ValueError("child IDs must be unique")
    if len(set(colors)) != len(colors):
        raise ValueError("child colors must be distinguishable")
    if len(widths) < 2:
        raise ValueError("children must have distinct widths to discriminate homogeneous allocation")
    return data


def parse_source_ui(path=None):
    target = Path(path) if path is not None else HERE / "source.ui"
    root = ET.fromstring(target.read_text(encoding="utf-8"))
    if root.tag != "interface":
        raise ValueError(f"expected <interface> root, got <{root.tag}>")
    boxes = {}
    for elem in root.findall("object"):
        obj_id = elem.attrib.get("id")
        obj_class = elem.attrib.get("class")
        if not obj_id or not obj_class:
            raise ValueError("every top-level <object> in source.ui needs class and id")
        props = {prop.attrib["name"]: (prop.text or "") for prop in elem.findall("property")}
        children = []
        for child_wrap in elem.findall("child"):
            child_obj = child_wrap.find("object")
            if child_obj is None:
                raise ValueError(f"empty <child> in {obj_id}")
            cprops = {prop.attrib["name"]: (prop.text or "") for prop in child_obj.findall("property")}
            children.append({
                "id": child_obj.attrib.get("id"),
                "class": child_obj.attrib.get("class"),
                "properties": cprops,
            })
        boxes[obj_id] = {"class": obj_class, "properties": props, "children": children}
    return boxes


def build_css(authored):
    bg = authored["background"]
    parts = [
        "window, box {"
        f" background-color: {bg};"
        " padding: 0; margin: 0; border: none; border-radius: 0;"
        " box-shadow: none; outline: none; min-width: 0; min-height: 0; }"
    ]
    for child in authored["children"]:
        parts.append(
            f"#{child['id']} {{"
            f" background-color: {child['color']};"
            " padding: 0; margin: 0; border: none; border-radius: 0;"
            " box-shadow: none; outline: none; min-width: 0; min-height: 0; }"
        )
    return " ".join(parts)


def orientation_to_axis(orientation, horizontal_value, vertical_value):
    if orientation == horizontal_value:
        return "horizontal"
    if orientation == vertical_value:
        return "vertical"
    raise ValueError(f"unsupported Gtk.Orientation: {orientation!r}")


def axis_to_orientation(axis, horizontal_value, vertical_value):
    if axis == "horizontal":
        return horizontal_value
    if axis == "vertical":
        return vertical_value
    raise ValueError(f"unsupported axis name: {axis!r}")


def extract_from_box(box, horizontal_value, vertical_value):
    """Read axis, children, spacing, and homogeneous directly from a live GtkBox."""
    axis = orientation_to_axis(box.get_orientation(), horizontal_value, vertical_value)
    spacing = int(box.get_spacing())
    homogeneous = bool(box.get_homogeneous())
    children = []
    widgets = {}
    child = box.get_first_child()
    while child is not None:
        name = child.get_name()
        if not name:
            raise RuntimeError("box child widget has no name")
        children.append(name)
        widgets[name] = child
        child = child.get_next_sibling()
    if len(children) < 2:
        raise RuntimeError(f"expected at least 2 children in GtkBox, found {len(children)}")
    values = {
        "axis": axis,
        "children": children,
        "spacing": spacing,
    }
    if homogeneous:
        values["homogeneous"] = True
    return {
        "operation": "Gtk.Box.orientation",
        "values": values,
        "liveBox": {
            "axis": axis,
            "orientation": axis,
            "spacing": spacing,
            "homogeneous": homogeneous,
            "children": children,
        },
        "widgets": widgets,
    }


def realize_into_box(box, plan, child_factory, horizontal_value, vertical_value):
    """Configure a fresh GtkBox solely from a lowered box-allocate plan."""
    if plan.get("operation") != "box-allocate":
        raise ValueError(f"expected box-allocate operation, got {plan.get('operation')!r}")
    fields = plan.get("fields") or {}
    axis = fields.get("axis")
    spacing = fields.get("spacing")
    children = fields.get("children")
    if not isinstance(spacing, int) or isinstance(spacing, bool) or spacing < 0:
        raise ValueError(f"invalid lowered spacing: {spacing!r}")
    if not isinstance(children, list) or len(children) < 2:
        raise ValueError("lowered plan has fewer than two children")
    platform_fields = plan.get("platformFields") or {}
    homogeneous = bool(platform_fields.get("homogeneous", False))

    box.set_orientation(axis_to_orientation(axis, horizontal_value, vertical_value))
    box.set_spacing(spacing)
    box.set_homogeneous(homogeneous)
    widgets = {}
    for child_id in children:
        widget = child_factory(child_id)
        if widget is None:
            raise KeyError(f"unknown child widget in lowered plan: {child_id}")
        box.append(widget)
        widgets[child_id] = widget
    return {"widgets": widgets, "appliedHomogeneous": homogeneous}


def linked_runtime():
    rows = []
    seen = set()
    interesting = ("libgtk-4", "libglib-2.0", "libgobject-2.0", "libpango-1.0", "libcairo.so")
    try:
        lines = Path("/proc/self/maps").read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError as error:
        return {"error": str(error), "maps": []}
    for line in lines:
        parts = line.split()
        if len(parts) < 6:
            continue
        path = parts[-1]
        if not path.startswith("/") or path in seen:
            continue
        if not any(token in path for token in interesting):
            continue
        seen.add(path)
        try:
            data = Path(path).read_bytes()
            stat = os.stat(path)
        except OSError as error:
            rows.append({"path": path, "error": str(error)})
            continue
        rows.append({
            "path": path,
            "sha256": hashlib.sha256(data).hexdigest(),
            "size": stat.st_size,
        })
    marker = None
    marker_path = Path("/etc/gtk-pinned-runtime")
    if marker_path.is_file():
        marker = marker_path.read_text(encoding="utf-8")
    return {"maps": rows, "runtimeMarker": marker}


def _read_bounds(widget, window):
    result = widget.compute_bounds(window)
    if isinstance(result, tuple):
        ok, rect = result[0], result[1]
    else:
        ok, rect = True, result
    if not ok:
        return None
    if hasattr(rect, "get_x"):
        return [float(rect.get_x()), float(rect.get_y()), float(rect.get_width()), float(rect.get_height())]
    return [float(rect.origin.x), float(rect.origin.y), float(rect.size.width), float(rect.size.height)]


def _wait_for_stable_box(GLib, window, box, widgets, width, height, timeout_s=4.0):
    ctx = GLib.MainContext.default()
    deadline = time.monotonic() + timeout_s
    last = None
    stable_ticks = 0
    ordered_names = list(widgets.keys())
    while time.monotonic() < deadline:
        while ctx.pending():
            ctx.iteration(False)
        box_bounds = _read_bounds(box, window)
        child_bounds = {name: _read_bounds(widgets[name], window) for name in ordered_names}
        stage = window.get_child()
        ready = (
            window.get_width() == width
            and window.get_height() == height
            and stage is not None
            and stage.get_width() == width
            and stage.get_height() == height
            and box_bounds is not None
            and box_bounds[2] > 0
            and box_bounds[3] > 0
            and all(
                widgets[name].get_width() > 0
                and widgets[name].get_height() > 0
                and child_bounds[name] is not None
                and child_bounds[name][2] > 0
                and child_bounds[name][3] > 0
                for name in ordered_names
            )
        )
        if ready:
            snapshot = (box_bounds, child_bounds)
            if snapshot == last:
                stable_ticks += 1
                if stable_ticks >= 3:
                    return box_bounds, child_bounds
            else:
                last = snapshot
                stable_ticks = 0
        time.sleep(0.02)
    raise RuntimeError(f"box layout failed to stabilize before timeout (last={last})")


def _new_stage_box(Gtk):
    stage = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    stage.set_name("stage")
    stage.set_halign(Gtk.Align.FILL)
    stage.set_valign(Gtk.Align.FILL)
    stage.set_hexpand(True)
    stage.set_vexpand(True)
    return stage


def _new_independent_box(Gtk, name):
    box = Gtk.Box()
    box.set_name(name)
    box.set_halign(Gtk.Align.START)
    box.set_valign(Gtk.Align.START)
    box.set_hexpand(False)
    box.set_vexpand(False)
    return box


def _new_fresh_child(Gtk, spec):
    widget = Gtk.DrawingArea()
    widget.set_name(spec["id"])
    widget.set_halign(Gtk.Align.START)
    widget.set_valign(Gtk.Align.START)
    widget.set_hexpand(False)
    widget.set_vexpand(False)
    widget.set_can_focus(False)
    widget.set_focusable(False)
    widget.set_size_request(int(spec["width"]), int(spec["height"]))
    return widget


def run_capture(phase, out_dir, authored_path=None):
    if phase not in ("extract", "realize"):
        raise ValueError(f"phase must be 'extract' or 'realize', got {phase!r}")
    sys.path.insert(0, str(HERE.parent / "gtk-grid-native"))
    from probe import gtk_version, import_gtk, snapshot_window

    Gdk, GLib, Gtk = import_gtk()
    from gi.repository import GdkX11

    Gtk.init()
    version = gtk_version(Gtk)["version"]
    assert version == PINNED_GTK_VERSION, f"expected GTK {PINNED_GTK_VERSION}, got {version}"

    authored = load_authored(authored_path)
    child_specs = {child["id"]: child for child in authored["children"]}
    css = Gtk.CssProvider()
    css_text = build_css(authored)
    if hasattr(css, "load_from_string"):
        css.load_from_string(css_text)
    else:
        css.load_from_data(css_text.encode("utf-8"))
    Gtk.StyleContext.add_provider_for_display(
        Gdk.Display.get_default(),
        css,
        Gtk.STYLE_PROVIDER_PRIORITY_USER,
    )

    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    scale = int(os.environ["GDK_SCALE"])
    linked = linked_runtime()
    modes = EXTRACT_MODES if phase == "extract" else REALIZE_MODES
    plan_key_by_mode = {
        "target": "target",
        "repeat": "repeat",
        "flipped": "flipped",
        "homogeneous-dropped": "homogeneousDropped",
        "homogeneous-replayed": "homogeneousReplayed",
    }

    for width, height in VIEWPORTS:
        case = out / f"{width}-{scale}"
        case.mkdir(parents=True, exist_ok=True)
        for mode in modes:
            if phase == "extract":
                builder = Gtk.Builder.new_from_file(str(HERE / "source.ui"))
                obj_id = authored["boxId"] if mode == "source" else authored["homogeneousBoxId"]
                box = builder.get_object(obj_id)
                assert box is not None, f"missing authored box {obj_id}"
                initial = extract_from_box(box, Gtk.Orientation.HORIZONTAL, Gtk.Orientation.VERTICAL)
                widgets = initial["widgets"]
            else:
                lowered = json.loads((case / "lowered.json").read_text(encoding="utf-8"))
                plan = lowered[plan_key_by_mode[mode]]
                box = _new_independent_box(Gtk, f"realized-{mode}")
                realized = realize_into_box(
                    box,
                    plan,
                    lambda child_id: _new_fresh_child(Gtk, child_specs[child_id]) if child_id in child_specs else None,
                    Gtk.Orientation.HORIZONTAL,
                    Gtk.Orientation.VERTICAL,
                )
                widgets = realized["widgets"]

            stage = _new_stage_box(Gtk)
            stage.append(box)
            window = Gtk.Window(decorated=False, resizable=False)
            window.set_default_size(width, height)
            window.set_child(stage)
            window.present()

            box_bounds, child_bounds = _wait_for_stable_box(GLib, window, box, widgets, width, height)
            assert window.get_scale_factor() == scale

            extracted = extract_from_box(box, Gtk.Orientation.HORIZONTAL, Gtk.Orientation.VERTICAL)
            if mode == "source":
                (case / "read.json").write_text(
                    json.dumps(
                        {"operation": extracted["operation"], "values": extracted["values"]},
                        indent=2,
                        ensure_ascii=False,
                    )
                    + "\n",
                    encoding="utf-8",
                )
            elif mode == "homogeneous-source":
                (case / "read-homogeneous.json").write_text(
                    json.dumps(
                        {"operation": extracted["operation"], "values": extracted["values"]},
                        indent=2,
                        ensure_ascii=False,
                    )
                    + "\n",
                    encoding="utf-8",
                )

            window.get_display().sync()
            xid = GdkX11.X11Surface.get_xid(window.get_surface())
            xwd = subprocess.check_output(["xwd", "-silent", "-nobdrs", "-screen", "-id", hex(xid)])
            (case / f"{mode}.xwd.gz").write_bytes(gzip.compress(xwd, mtime=0))
            snap = snapshot_window(window, str(case / f"{mode}.png"))
            assert [snap["width"], snap["height"]] == [width * scale, height * scale]

            record = {
                "gtk": version,
                "backend": os.environ.get("GDK_BACKEND"),
                "mode": mode,
                "viewport": [width, height],
                "scale": scale,
                "liveBox": extracted["liveBox"],
                "boxBounds": box_bounds,
                "bounds": child_bounds,
                "linked": linked,
                "capture": snap,
                "x11": {"xid": hex(xid), "xwdSha256": hashlib.sha256(xwd).hexdigest()},
            }
            (case / f"{mode}.json").write_text(
                json.dumps(record, indent=2, ensure_ascii=False) + "\n",
                encoding="utf-8",
            )
            window.destroy()


def main():
    args = sys.argv[1:]
    authored_path = None
    if "--authored" in args:
        idx = args.index("--authored")
        if idx + 1 >= len(args):
            raise SystemExit("missing value for --authored")
        authored_path = args[idx + 1]
        del args[idx : idx + 2]
    if len(args) != 2:
        raise SystemExit("usage: capture.py [--authored <path>] <extract|realize> <out-dir>")
    run_capture(args[0], args[1], authored_path=authored_path)


if __name__ == "__main__":
    main()
