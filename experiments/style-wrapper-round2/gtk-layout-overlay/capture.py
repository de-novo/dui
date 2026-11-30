#!/usr/bin/env python3
"""Capture authored GtkOverlay widgets or independently realize lowered layout.overlay plans.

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
EXTRACT_MODES = (
    "source",
    "measure-false-source",
    "measure-true-source",
)
REALIZE_MODES = (
    "target",
    "repeat",
    "reordered",
    "shifted",
    "measure-dropped",
    "measure-replayed",
)
ALIGN_TOKENS = {
    ("fill", "fill"): "fill",
    ("start", "start"): "topStart",
    ("center", "start"): "topCenter",
    ("end", "start"): "topEnd",
    ("start", "center"): "centerStart",
    ("center", "center"): "center",
    ("end", "center"): "centerEnd",
    ("start", "end"): "bottomStart",
    ("center", "end"): "bottomCenter",
    ("end", "end"): "bottomEnd",
}
TOKEN_TO_ALIGN_NAMES = {token: pair for pair, token in ALIGN_TOKENS.items()}


def load_authored(path=None):
    target = Path(path) if path is not None else HERE / "authored.json"
    data = json.loads(target.read_text(encoding="utf-8"))
    if data.get("meaning") != "layout.overlay":
        raise ValueError(f"invalid authored meaning: {data.get('meaning')!r}")
    if data.get("sourceOperation") != "Gtk.Overlay":
        raise ValueError(f"invalid sourceOperation: {data.get('sourceOperation')!r}")
    if data.get("targetOperation") != "overlay-child":
        raise ValueError(f"invalid targetOperation: {data.get('targetOperation')!r}")
    children = data.get("children")
    if not isinstance(children, list) or len(children) < 3:
        raise ValueError("authored.json must declare at least three child templates")
    ids = [child["id"] for child in children]
    colors = [child["color"].lower() for child in children]
    if len(set(ids)) != len(ids):
        raise ValueError("child IDs must be unique")
    if len(set(colors)) != len(colors):
        raise ValueError("child colors must be distinguishable")
    for child in children:
        if int(child["width"]) <= 0 or int(child["height"]) <= 0:
            raise ValueError(f"child {child['id']} must have positive dimensions")
    return data


def _parse_child_object(child_obj, role):
    cprops = {prop.attrib["name"]: (prop.text or "") for prop in child_obj.findall("property")}
    layout_el = child_obj.find("layout")
    layout_props = {}
    if layout_el is not None:
        layout_props = {prop.attrib["name"]: (prop.text or "") for prop in layout_el.findall("property")}
    return {
        "id": child_obj.attrib.get("id"),
        "class": child_obj.attrib.get("class"),
        "role": role,
        "properties": cprops,
        "layout": layout_props,
    }


def parse_source_ui(path=None):
    target = Path(path) if path is not None else HERE / "source.ui"
    root = ET.fromstring(target.read_text(encoding="utf-8"))
    if root.tag != "interface":
        raise ValueError(f"expected <interface> root, got <{root.tag}>")
    overlays = {}
    for elem in root.findall("object"):
        obj_id = elem.attrib.get("id")
        obj_class = elem.attrib.get("class")
        if not obj_id or not obj_class:
            raise ValueError("every top-level <object> in source.ui needs class and id")
        props = {}
        children = []
        for prop in elem.findall("property"):
            name = prop.attrib["name"]
            nested = prop.find("object")
            if name == "child" and nested is not None:
                children.append(_parse_child_object(nested, "main"))
            else:
                props[name] = prop.text or ""
        for child_wrap in elem.findall("child"):
            child_obj = child_wrap.find("object")
            if child_obj is None:
                raise ValueError(f"empty <child> in {obj_id}")
            child_type = child_wrap.attrib.get("type")
            role = "overlay" if child_type == "overlay" else "main"
            children.append(_parse_child_object(child_obj, role))
        overlays[obj_id] = {"class": obj_class, "properties": props, "children": children}
    return overlays


def build_css(authored):
    bg = authored["background"]
    parts = [
        "window, box {"
        f" background-color: {bg};"
        " padding: 0; margin: 0; border: none; border-radius: 0;"
        " box-shadow: none; outline: none; min-width: 0; min-height: 0; }",
        "overlay {"
        " background-color: transparent;"
        " padding: 0; margin: 0; border: none; border-radius: 0;"
        " box-shadow: none; outline: none; min-width: 0; min-height: 0; }",
    ]
    for child in authored["children"]:
        parts.append(
            f"#{child['id']} {{"
            f" background-color: {child['color']};"
            " padding: 0; margin: 0; border: none; border-radius: 0;"
            " box-shadow: none; outline: none; min-width: 0; min-height: 0; }"
        )
    return " ".join(parts)


def align_pair_to_token(halign, valign, align_map):
    reverse = {value: key for key, value in align_map.items()}
    if halign not in reverse or valign not in reverse:
        raise ValueError(f"unsupported Gtk.Align pair: ({halign!r}, {valign!r})")
    pair = (reverse[halign], reverse[valign])
    if pair not in ALIGN_TOKENS:
        raise ValueError(f"unsupported alignment combination: {pair!r}")
    return ALIGN_TOKENS[pair]


def token_to_align_pair(token, align_map):
    if token not in TOKEN_TO_ALIGN_NAMES:
        raise ValueError(f"unsupported alignment token: {token!r}")
    h_name, v_name = TOKEN_TO_ALIGN_NAMES[token]
    return align_map[h_name], align_map[v_name]


def overflow_to_name(overflow, overflow_map):
    for name, value in overflow_map.items():
        if overflow == value:
            return name
    raise ValueError(f"unsupported Gtk.Overflow value: {overflow!r}")


def extract_from_overlay(overlay, align_map, overflow_map):
    """Read live children order, alignment, margins/offsets, childClip, and measure-overlay from a GtkOverlay."""
    main_child = overlay.get_child()
    if main_child is None:
        raise RuntimeError("GtkOverlay has no main child")
    ordered_widgets = []
    child = overlay.get_first_child()
    while child is not None:
        ordered_widgets.append(child)
        child = child.get_next_sibling()
    if len(ordered_widgets) < 2:
        raise RuntimeError(f"expected at least 2 children in GtkOverlay, found {len(ordered_widgets)}")
    if ordered_widgets[0] is not main_child:
        raise RuntimeError("GtkOverlay main child is not first in widget paint order")

    children = []
    alignment = {}
    offsets = {}
    measure_overlay = []
    clip_overlay = []
    widgets = {}

    for index, widget in enumerate(ordered_widgets):
        name = widget.get_name()
        if not name:
            raise RuntimeError("overlay child widget has no name")
        if name in widgets:
            raise RuntimeError(f"duplicate overlay child name: {name}")
        children.append(name)
        widgets[name] = widget
        alignment[name] = align_pair_to_token(widget.get_halign(), widget.get_valign(), align_map)
        offsets[name] = {
            "start": int(widget.get_margin_start()),
            "top": int(widget.get_margin_top()),
            "end": int(widget.get_margin_end()),
            "bottom": int(widget.get_margin_bottom()),
        }
        if index > 0:
            if bool(overlay.get_measure_overlay(widget)):
                measure_overlay.append(name)
            if bool(overlay.get_clip_overlay(widget)):
                clip_overlay.append(name)

    overflow_name = overflow_to_name(overlay.get_overflow(), overflow_map)
    child_clip = "visible" if (overflow_name == "visible" and not clip_overlay) else "bounds"

    values = {
        "children": children,
        "alignment": alignment,
        "offsets": offsets,
        "childClip": child_clip,
    }
    if measure_overlay:
        values["measureOverlay"] = measure_overlay

    return {
        "operation": "Gtk.Overlay",
        "values": values,
        "liveOverlay": {
            "mainChild": children[0],
            "overlayChildren": children[1:],
            "children": children,
            "alignment": alignment,
            "offsets": offsets,
            "childClip": child_clip,
            "overflow": overflow_name,
            "measureOverlay": measure_overlay,
            "clipOverlay": clip_overlay,
        },
        "widgets": widgets,
    }


def realize_into_overlay(overlay, plan, child_factory, align_map, overflow_map):
    """Configure a fresh GtkOverlay solely from a lowered overlay-child plan."""
    if plan.get("operation") != "overlay-child":
        raise ValueError(f"expected overlay-child operation, got {plan.get('operation')!r}")
    fields = plan.get("fields") or {}
    children = fields.get("children")
    alignment = fields.get("alignment") or {}
    offsets = fields.get("offsets") or {}
    child_clip = fields.get("childClip")

    if not isinstance(children, list) or len(children) < 2:
        raise ValueError("lowered overlay plan must declare at least two children")
    if len(set(children)) != len(children):
        raise ValueError("lowered overlay plan has duplicate child IDs")
    if child_clip != "visible":
        raise ValueError(f"untested childClip policy in realize_into_overlay: {child_clip!r}")

    platform_fields = plan.get("platformFields") or {}
    measure_overlay = list(platform_fields.get("measureOverlay", []))
    overlay_id_set = set(children[1:])
    for measured_id in measure_overlay:
        if measured_id not in overlay_id_set:
            raise ValueError(f"measureOverlay entry is not an overlay child: {measured_id!r}")

    overlay.set_overflow(overflow_map["visible"])
    widgets = {}
    for index, child_id in enumerate(children):
        widget = child_factory(child_id)
        if widget is None:
            raise KeyError(f"unknown child widget in lowered plan: {child_id}")
        halign, valign = token_to_align_pair(alignment[child_id], align_map)
        widget.set_halign(halign)
        widget.set_valign(valign)
        off = offsets[child_id]
        widget.set_margin_start(int(off["start"]))
        widget.set_margin_top(int(off["top"]))
        widget.set_margin_end(int(off["end"]))
        widget.set_margin_bottom(int(off["bottom"]))
        if index == 0:
            overlay.set_child(widget)
        else:
            overlay.add_overlay(widget)
            overlay.set_measure_overlay(widget, child_id in measure_overlay)
            overlay.set_clip_overlay(widget, False)
        widgets[child_id] = widget

    return {
        "widgets": widgets,
        "appliedMeasureOverlay": measure_overlay,
        "appliedChildClip": child_clip,
    }


def read_overlay_measure(overlay, horizontal_value, vertical_value):
    h_res = tuple(overlay.measure(horizontal_value, -1))
    v_res = tuple(overlay.measure(vertical_value, -1))
    return {
        "horizontal": {"min": int(h_res[0]), "nat": int(h_res[1])},
        "vertical": {"min": int(v_res[0]), "nat": int(v_res[1])},
    }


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


def _wait_for_stable_overlay(GLib, Gtk, window, overlay, widgets, width, height, timeout_s=4.0):
    ctx = GLib.MainContext.default()
    deadline = time.monotonic() + timeout_s
    last = None
    stable_ticks = 0
    ordered_names = list(widgets.keys())
    while time.monotonic() < deadline:
        while ctx.pending():
            ctx.iteration(False)
        overlay_bounds = _read_bounds(overlay, window)
        overlay_measure = read_overlay_measure(
            overlay,
            Gtk.Orientation.HORIZONTAL,
            Gtk.Orientation.VERTICAL,
        )
        child_bounds = {name: _read_bounds(widgets[name], window) for name in ordered_names}
        stage = window.get_child()
        ready = (
            window.get_width() == width
            and window.get_height() == height
            and stage is not None
            and stage.get_width() == width
            and stage.get_height() == height
            and overlay_bounds is not None
            and overlay_bounds[2] > 0
            and overlay_bounds[3] > 0
            and overlay_measure["horizontal"]["nat"] > 0
            and overlay_measure["vertical"]["nat"] > 0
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
            snapshot = (overlay_bounds, overlay_measure, child_bounds)
            if snapshot == last:
                stable_ticks += 1
                if stable_ticks >= 3:
                    return overlay_bounds, overlay_measure, child_bounds
            else:
                last = snapshot
                stable_ticks = 0
        time.sleep(0.02)
    raise RuntimeError(f"overlay layout failed to stabilize before timeout (last={last})")


def _new_stage_box(Gtk):
    stage = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    stage.set_name("stage")
    stage.set_halign(Gtk.Align.FILL)
    stage.set_valign(Gtk.Align.FILL)
    stage.set_hexpand(True)
    stage.set_vexpand(True)
    return stage


def _new_independent_overlay(Gtk, name):
    overlay = Gtk.Overlay()
    overlay.set_name(name)
    overlay.set_halign(Gtk.Align.START)
    overlay.set_valign(Gtk.Align.START)
    overlay.set_hexpand(False)
    overlay.set_vexpand(False)
    return overlay


def _new_fresh_child(Gtk, spec):
    widget = Gtk.DrawingArea()
    widget.set_name(spec["id"])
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

    align_map = {
        "fill": Gtk.Align.FILL,
        "start": Gtk.Align.START,
        "center": Gtk.Align.CENTER,
        "end": Gtk.Align.END,
    }
    overflow_map = {
        "visible": Gtk.Overflow.VISIBLE,
        "hidden": Gtk.Overflow.HIDDEN,
    }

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

    extract_object_id = {
        "source": authored["primaryOverlayId"],
        "measure-false-source": authored["measureFalseOverlayId"],
        "measure-true-source": authored["measureTrueOverlayId"],
    }
    extract_read_file = {
        "source": "read.json",
        "measure-false-source": "read-measure-false.json",
        "measure-true-source": "read-measure-true.json",
    }
    plan_key_by_mode = {
        "target": "target",
        "repeat": "repeat",
        "reordered": "reordered",
        "shifted": "shifted",
        "measure-dropped": "measureTrueDropped",
        "measure-replayed": "measureTrueReplayed",
    }

    for width, height in VIEWPORTS:
        case = out / f"{width}-{scale}"
        case.mkdir(parents=True, exist_ok=True)
        for mode in modes:
            if phase == "extract":
                builder = Gtk.Builder.new_from_file(str(HERE / "source.ui"))
                obj_id = extract_object_id[mode]
                overlay = builder.get_object(obj_id)
                assert overlay is not None, f"missing authored overlay {obj_id}"
                initial = extract_from_overlay(overlay, align_map, overflow_map)
                widgets = initial["widgets"]
            else:
                lowered = json.loads((case / "lowered.json").read_text(encoding="utf-8"))
                plan = lowered[plan_key_by_mode[mode]]
                overlay = _new_independent_overlay(Gtk, f"realized-{mode}")
                realized = realize_into_overlay(
                    overlay,
                    plan,
                    lambda child_id: _new_fresh_child(Gtk, child_specs[child_id]) if child_id in child_specs else None,
                    align_map,
                    overflow_map,
                )
                widgets = realized["widgets"]

            stage = _new_stage_box(Gtk)
            stage.append(overlay)
            window = Gtk.Window(decorated=False, resizable=False)
            window.set_default_size(width, height)
            window.set_child(stage)
            window.present()

            overlay_bounds, overlay_measure, child_bounds = _wait_for_stable_overlay(
                GLib,
                Gtk,
                window,
                overlay,
                widgets,
                width,
                height,
            )
            assert window.get_scale_factor() == scale

            extracted = extract_from_overlay(overlay, align_map, overflow_map)
            if phase == "extract":
                (case / extract_read_file[mode]).write_text(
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
                "liveOverlay": extracted["liveOverlay"],
                "overlayMeasure": overlay_measure,
                "overlayBounds": overlay_bounds,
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
