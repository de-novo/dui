#!/usr/bin/env python3
"""Capture an authored GtkTextView with a child anchor or independently realize lowered plans.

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
import unicodedata
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
VIEWPORTS = ((390, 844), (1440, 920))
PINNED_GTK_VERSION = "4.24.1"


def load_authored(path=None):
    target = Path(path) if path is not None else HERE / "authored.json"
    data = json.loads(target.read_text(encoding="utf-8"))
    if data.get("direction") not in ("ltr", "rtl"):
        raise ValueError(f"invalid authored direction: {data.get('direction')!r}")
    insertions = data.get("insertions")
    if not isinstance(insertions, list) or len(insertions) < 3:
        raise ValueError("authored.json must declare at least three insertions")
    anchors = [entry for entry in insertions if entry.get("type") == "child-anchor"]
    if len(anchors) != 1:
        raise ValueError(f"authored.json must declare one child-anchor, found {len(anchors)}")
    return data


def parse_source_ui(path=None):
    target = Path(path) if path is not None else HERE / "source.ui"
    root = ET.fromstring(target.read_text(encoding="utf-8"))
    if root.tag != "interface":
        raise ValueError(f"expected <interface> root, got <{root.tag}>")
    objects = {}
    for elem in root.findall("object"):
        obj_id = elem.attrib.get("id")
        obj_class = elem.attrib.get("class")
        if not obj_id or not obj_class:
            raise ValueError("every <object> in source.ui needs class and id")
        props = {prop.attrib["name"]: (prop.text or "") for prop in elem.findall("property")}
        objects[obj_id] = {"class": obj_class, "properties": props}
    return objects


def build_css(authored):
    widget = authored["widget"]
    widget_id = widget["id"]
    bg = authored["background"]
    fg = authored["textColor"]
    family = authored["fontFamily"]
    size_px = int(authored["fontSizePx"])
    chip_color = widget["color"]
    chip_w = int(widget["width"])
    chip_h = int(widget["height"])
    return (
        "window, textview, textview text {"
        f" background-color: {bg}; color: {fg};"
        f' font-family: "{family}", sans-serif; font-size: {size_px}px;'
        " padding: 0; margin: 0; border: none; border-radius: 0; box-shadow: none; outline: none; }"
        f" #{widget_id} {{"
        f" background-color: {chip_color}; min-width: {chip_w}px; min-height: {chip_h}px;"
        " padding: 0; margin: 0; border: none; border-radius: 0; box-shadow: none; outline: none; }"
    )


def normalize_rect(rect):
    """Normalize a [x, y, w, h] rectangle, handling negative Pango RTL widths."""
    x, y, w, h = rect
    x0 = min(x, x + w)
    x1 = max(x, x + w)
    y0 = min(y, y + h)
    y1 = max(y, y + h)
    return [x0, y0, x1 - x0, y1 - y0]


def direction_to_name(direction, ltr_value, rtl_value, none_value=None, default_direction=None):
    effective = direction
    if none_value is not None and effective == none_value:
        effective = default_direction
    if effective == ltr_value:
        return "ltr"
    if effective == rtl_value:
        return "rtl"
    raise ValueError(f"unsupported Gtk.TextDirection: {direction!r}")


def raw_direction_name(direction, ltr_value, rtl_value, none_value=None):
    if none_value is not None and direction == none_value:
        return "none"
    if direction == ltr_value:
        return "ltr"
    if direction == rtl_value:
        return "rtl"
    raise ValueError(f"unsupported Gtk.TextDirection: {direction!r}")


def name_to_direction(name, ltr_value, rtl_value):
    if name == "ltr":
        return ltr_value
    if name == "rtl":
        return rtl_value
    raise ValueError(f"unsupported direction name: {name!r}")


def populate_authored_text_view(view, authored, widget_lookup, ltr_value, rtl_value):
    view.set_direction(name_to_direction(authored["direction"], ltr_value, rtl_value))
    buf = view.get_buffer()
    anchors = []
    for entry in authored["insertions"]:
        kind = entry.get("type")
        if kind == "text":
            buf.insert(buf.get_end_iter(), entry["text"], -1)
        elif kind == "child-anchor":
            widget_id = entry["widgetId"]
            offset = buf.get_end_iter().get_offset()
            anchor = buf.create_child_anchor(buf.get_end_iter())
            widget = widget_lookup(widget_id)
            if widget is None:
                raise KeyError(f"missing authored widget: {widget_id}")
            view.add_child_at_anchor(widget, anchor)
            anchors.append({
                "widget": widget_id,
                "offset": offset,
                "anchor": anchor,
                "widget_obj": widget,
            })
        else:
            raise ValueError(f"unknown authored insertion type: {kind!r}")
    return anchors


def extract_from_text_view(view, ltr_value, rtl_value, none_value=None, default_direction=None):
    """Read runs and direction directly from a live GtkTextView/GtkTextBuffer."""
    buf = view.get_buffer()
    it = buf.get_start_iter()
    end = buf.get_end_iter()
    runs = []
    anchors = []
    pending = []
    buffer_chars = []

    def flush_text():
        if pending:
            runs.append({"kind": "text", "text": "".join(pending)})
            pending.clear()

    while not it.equal(end):
        anchor = it.get_child_anchor()
        if anchor is not None:
            flush_text()
            widgets = list(anchor.get_widgets())
            if len(widgets) != 1:
                raise RuntimeError(f"expected 1 widget at anchor, found {len(widgets)}")
            widget = widgets[0]
            widget_name = widget.get_name()
            if not widget_name:
                raise RuntimeError("anchored widget has no name")
            runs.append({"kind": "anchor", "widget": widget_name})
            anchors.append({
                "widget": widget_name,
                "offset": int(it.get_offset()),
                "anchor": anchor,
                "widget_obj": widget,
            })
            buffer_chars.append("\ufffc")
        else:
            ch = it.get_char()
            pending.append(ch)
            buffer_chars.append(ch)
        if not it.forward_char():
            break
    flush_text()

    direction = direction_to_name(
        view.get_direction(),
        ltr_value,
        rtl_value,
        none_value=none_value,
        default_direction=default_direction,
    )
    return {
        "operation": "Gtk.TextView.anchor",
        "values": {
            "runs": runs,
            "direction": direction,
        },
        "anchors": anchors,
        "bufferText": "".join(buffer_chars),
    }


def measure_char_locations(view, widget_window_type=None):
    """Read live per-character iter locations and widget coordinates from a GtkTextView."""
    buf = view.get_buffer()
    it = buf.get_start_iter()
    end = buf.get_end_iter()
    locations = []
    run_index = -1
    in_text = False

    while not it.equal(end):
        anchor = it.get_child_anchor()
        if anchor is not None:
            run_index += 1
            in_text = False
            ch = "\ufffc"
            kind = "anchor"
        else:
            if not in_text:
                run_index += 1
                in_text = True
            ch = it.get_char()
            kind = "text"

        rect = view.get_iter_location(it)
        raw_rect = [int(rect.x), int(rect.y), int(rect.width), int(rect.height)]
        visual_rect = normalize_rect(raw_rect)
        if widget_window_type is not None and hasattr(view, "buffer_to_window_coords"):
            wx, wy = view.buffer_to_window_coords(widget_window_type, raw_rect[0], raw_rect[1])
            widget_rect = normalize_rect([int(wx), int(wy), raw_rect[2], raw_rect[3]])
        else:
            widget_rect = list(visual_rect)

        locations.append({
            "offset": int(it.get_offset()),
            "runIndex": run_index,
            "kind": kind,
            "char": ch,
            "codepoint": f"U+{ord(ch):04X}",
            "bidi": unicodedata.bidirectional(ch),
            "iterRect": raw_rect,
            "visualRect": visual_rect,
            "widgetRect": widget_rect,
        })
        if not it.forward_char():
            break

    return locations


def _union_rects(rects):
    x0 = min(r[0] for r in rects)
    y0 = min(r[1] for r in rects)
    x1 = max(r[0] + r[2] for r in rects)
    y1 = max(r[1] + r[3] for r in rects)
    return [x0, y0, x1 - x0, y1 - y0]


def summarize_visual_runs(runs, char_locations, widget_bounds_by_id=None):
    """Aggregate live character iter locations into per-run visual bounds and screen order."""
    run_bounds = []
    for idx, run in enumerate(runs):
        chars = [c for c in char_locations if c["runIndex"] == idx]
        if not chars:
            raise ValueError(f"no character locations recorded for run {idx}")
        all_rect = _union_rects([c["widgetRect"] for c in chars])
        if run["kind"] == "text":
            strong_chars = [c for c in chars if c["bidi"] in ("L", "R", "AL")]
            basis = strong_chars if strong_chars else chars
            strong_rect = _union_rects([c["widgetRect"] for c in basis])
            mids = [c["widgetRect"][0] + (c["widgetRect"][2] / 2.0) for c in strong_chars]
            if len(mids) == 0:
                intra_order = "none"
            elif len(mids) == 1:
                intra_order = "single"
            elif all(mids[i] >= mids[i + 1] for i in range(len(mids) - 1)) and mids[0] > mids[-1]:
                intra_order = "rtl"
            elif all(mids[i] <= mids[i + 1] for i in range(len(mids) - 1)) and mids[0] < mids[-1]:
                intra_order = "ltr"
            else:
                intra_order = "mixed"
            run_bounds.append({
                "runIndex": idx,
                "kind": "text",
                "text": run["text"],
                "startOffset": chars[0]["offset"],
                "endOffset": chars[-1]["offset"],
                "charCount": len(chars),
                "strongCharCount": len(strong_chars),
                "strongBidiClasses": sorted({c["bidi"] for c in strong_chars}),
                "allRect": all_rect,
                "strongRect": strong_rect,
                "intraRunOrder": intra_order,
            })
        elif run["kind"] == "anchor":
            wb = (widget_bounds_by_id or {}).get(run["widget"])
            run_bounds.append({
                "runIndex": idx,
                "kind": "anchor",
                "widget": run["widget"],
                "startOffset": chars[0]["offset"],
                "endOffset": chars[-1]["offset"],
                "charCount": len(chars),
                "allRect": all_rect,
                "strongRect": all_rect,
                "widgetBounds": wb,
            })
        else:
            raise ValueError(f"unsupported run kind: {run['kind']!r}")

    ordered = sorted(
        run_bounds,
        key=lambda entry: (entry["strongRect"][0], entry["strongRect"][0] + entry["strongRect"][2]),
    )
    visual_order = [
        {
            "runIndex": entry["runIndex"],
            "kind": entry["kind"],
            "label": entry["widget"] if entry["kind"] == "anchor" else entry["text"],
            "xMin": entry["strongRect"][0],
            "xMax": entry["strongRect"][0] + entry["strongRect"][2],
        }
        for entry in ordered
    ]
    return run_bounds, visual_order


def realize_into_text_view(view, plan, widget_lookup, ltr_value, rtl_value):
    """Populate a fresh GtkTextView solely from a lowered text-child-anchor plan."""
    if plan.get("operation") != "text-child-anchor":
        raise ValueError(f"expected text-child-anchor operation, got {plan.get('operation')!r}")
    fields = plan.get("fields") or {}
    direction = fields.get("direction")
    runs = fields.get("runs")
    if not isinstance(runs, list) or not runs:
        raise ValueError("lowered plan has no runs")
    view.set_direction(name_to_direction(direction, ltr_value, rtl_value))
    buf = view.get_buffer()
    anchors = []
    for run in runs:
        kind = run.get("kind")
        if kind == "text":
            buf.insert(buf.get_end_iter(), run["text"], -1)
        elif kind == "anchor":
            widget_id = run["widget"]
            widget = widget_lookup(widget_id)
            if widget is None:
                raise KeyError(f"unknown anchored widget in lowered plan: {widget_id}")
            offset = int(buf.get_end_iter().get_offset())
            anchor = buf.create_child_anchor(buf.get_end_iter())
            view.add_child_at_anchor(widget, anchor)
            anchors.append({
                "widget": widget_id,
                "offset": offset,
                "anchor": anchor,
                "widget_obj": widget,
            })
        else:
            raise ValueError(f"unsupported run kind in lowered plan: {kind!r}")
    return anchors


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


def _wait_for_stable_anchor(GLib, window, widget, width, height, timeout_s=4.0):
    ctx = GLib.MainContext.default()
    deadline = time.monotonic() + timeout_s
    last = None
    stable_ticks = 0
    while time.monotonic() < deadline:
        while ctx.pending():
            ctx.iteration(False)
        bounds = _read_bounds(widget, window)
        ready = (
            window.get_width() == width
            and window.get_height() == height
            and widget.get_width() > 0
            and widget.get_height() > 0
            and bounds is not None
            and bounds[2] > 0
            and bounds[3] > 0
        )
        if ready:
            if bounds == last:
                stable_ticks += 1
                if stable_ticks >= 3:
                    return bounds
            else:
                last = bounds
                stable_ticks = 0
        time.sleep(0.02)
    raise RuntimeError(f"anchored widget failed to stabilize before timeout (last={last})")


def _new_independent_text_view(Gtk):
    view = Gtk.TextView()
    view.set_name("inline-view")
    view.set_editable(False)
    view.set_cursor_visible(False)
    view.set_can_focus(False)
    view.set_focusable(False)
    view.set_wrap_mode(Gtk.WrapMode.NONE)
    view.set_left_margin(0)
    view.set_right_margin(0)
    view.set_top_margin(0)
    view.set_bottom_margin(0)
    view.set_pixels_above_lines(0)
    view.set_pixels_below_lines(0)
    view.set_hexpand(True)
    view.set_vexpand(True)
    return view


def _pango_direction_name(value, Pango):
    mapping = {
        int(Pango.Direction.LTR): "ltr",
        int(Pango.Direction.RTL): "rtl",
        int(Pango.Direction.TTB_LTR): "ttb-ltr",
        int(Pango.Direction.TTB_RTL): "ttb-rtl",
        int(Pango.Direction.WEAK_LTR): "weak-ltr",
        int(Pango.Direction.WEAK_RTL): "weak-rtl",
        int(Pango.Direction.NEUTRAL): "neutral",
    }
    return mapping.get(int(value), f"unknown({int(value)})")


def _inspect_live_direction(view, extracted, Gtk, Pango):
    ctx = view.get_pango_context()
    plain_text = "".join(r["text"] for r in extracted["values"]["runs"] if r["kind"] == "text")
    layout = view.create_pango_layout(plain_text)
    line = layout.get_line_readonly(0) if hasattr(layout, "get_line_readonly") else layout.get_line(0)
    if line is not None and hasattr(line, "get_resolved_direction"):
        resolved_dir = _pango_direction_name(line.get_resolved_direction(), Pango)
    elif hasattr(layout, "get_direction"):
        resolved_dir = _pango_direction_name(layout.get_direction(0), Pango)
    else:
        resolved_dir = None
    fonts_used = []
    run_levels = []
    try:
        it = layout.get_iter()
        while True:
            run = it.get_run_readonly() if hasattr(it, "get_run_readonly") else it.get_run()
            if run is not None and getattr(run, "item", None) is not None:
                run_levels.append(int(run.item.analysis.level))
                font = run.item.analysis.font
                if font is not None:
                    desc = font.describe().to_string()
                    if desc not in fonts_used:
                        fonts_used.append(desc)
            if not it.next_run():
                break
    except Exception as err:
        fonts_used = [f"error:{err}"]

    return {
        "widgetDirection": raw_direction_name(
            view.get_direction(),
            Gtk.TextDirection.LTR,
            Gtk.TextDirection.RTL,
            none_value=Gtk.TextDirection.NONE,
        ),
        "defaultWidgetDirection": raw_direction_name(
            Gtk.Widget.get_default_direction(),
            Gtk.TextDirection.LTR,
            Gtk.TextDirection.RTL,
            none_value=Gtk.TextDirection.NONE,
        ),
        "pangoContextBaseDir": _pango_direction_name(ctx.get_base_dir(), Pango),
        "bufferStrongBaseDir": _pango_direction_name(Pango.find_base_dir(extracted["bufferText"], -1), Pango),
        "pangoAutoDir": bool(layout.get_auto_dir()),
        "pangoResolvedDir": resolved_dir,
        "pangoRunLevels": run_levels,
        "pangoUnknownGlyphs": int(layout.get_unknown_glyphs_count()),
        "pangoFontsUsed": fonts_used,
        "justification": view.get_justification().value_nick,
    }


def _run_direction_control_probe(Gtk, GLib, Pango, authored, width, height):
    """Measure live GtkTextView layout across direction/script combinations without assuming set_direction forces base_dir."""
    cases = [
        (
            "rtl_widget_latin_text",
            "rtl",
            [
                {"type": "text", "text": "Left "},
                {"type": "child-anchor", "widgetId": authored["widget"]["id"]},
                {"type": "text", "text": " Right "},
            ],
        ),
        (
            "rtl_widget_latin_text_moved",
            "rtl",
            [
                {"type": "text", "text": "Left "},
                {"type": "text", "text": " Right "},
                {"type": "child-anchor", "widgetId": authored["widget"]["id"]},
            ],
        ),
        (
            "ltr_widget_rtl_text",
            "ltr",
            authored["insertions"],
        ),
        (
            "ltr_widget_rtl_text_moved",
            "ltr",
            [
                *[e for e in authored["insertions"] if e["type"] != "child-anchor"],
                *[e for e in authored["insertions"] if e["type"] == "child-anchor"],
            ],
        ),
    ]
    results = {}
    for label, direction, insertions in cases:
        builder = Gtk.Builder.new_from_file(str(HERE / "source.ui"))
        view = _new_independent_text_view(Gtk)
        probe_authored = dict(authored, direction=direction, insertions=insertions)
        anchors = populate_authored_text_view(
            view,
            probe_authored,
            lambda widget_id, b=builder: None if widget_id == "inline-view" else b.get_object(widget_id),
            Gtk.TextDirection.LTR,
            Gtk.TextDirection.RTL,
        )
        chip = anchors[0]["widget_obj"]
        window = Gtk.Window(decorated=False, resizable=False)
        window.set_default_size(width, height)
        window.set_child(view)
        window.present()
        chip_bounds = _wait_for_stable_anchor(GLib, window, chip, width, height)
        extracted = extract_from_text_view(
            view,
            Gtk.TextDirection.LTR,
            Gtk.TextDirection.RTL,
            none_value=Gtk.TextDirection.NONE,
            default_direction=Gtk.Widget.get_default_direction(),
        )
        anchor_iter = view.get_buffer().get_iter_at_child_anchor(extracted["anchors"][0]["anchor"])
        iter_rect = view.get_iter_location(anchor_iter)
        wx, wy = view.buffer_to_window_coords(Gtk.TextWindowType.WIDGET, int(iter_rect.x), int(iter_rect.y))
        char_locs = measure_char_locations(view, Gtk.TextWindowType.WIDGET)
        run_bounds, visual_order = summarize_visual_runs(
            extracted["values"]["runs"],
            char_locs,
            {authored["widget"]["id"]: chip_bounds},
        )
        results[label] = {
            "requestedDirection": direction,
            "bufferText": extracted["bufferText"],
            "runs": extracted["values"]["runs"],
            "directionInfo": _inspect_live_direction(view, extracted, Gtk, Pango),
            "anchorOffset": int(anchor_iter.get_offset()),
            "iterLocation": [int(iter_rect.x), int(iter_rect.y), int(iter_rect.width), int(iter_rect.height)],
            "iterWindowLocation": [int(wx), int(wy), int(iter_rect.width), int(iter_rect.height)],
            "bounds": {authored["widget"]["id"]: chip_bounds},
            "runVisualBounds": run_bounds,
            "measuredVisualOrder": visual_order,
        }
        window.destroy()
    return results


def run_capture(phase, out_dir, authored_path=None):
    if phase not in ("extract", "realize"):
        raise ValueError(f"phase must be 'extract' or 'realize', got {phase!r}")
    sys.path.insert(0, str(HERE.parent / "gtk-grid-native"))
    from probe import gtk_version, import_gtk, snapshot_window

    Gdk, GLib, Gtk = import_gtk()
    import gi

    gi.require_version("Pango", "1.0")
    from gi.repository import GdkX11, Pango

    Gtk.init()
    version = gtk_version(Gtk)["version"]
    assert version == PINNED_GTK_VERSION, f"expected GTK {PINNED_GTK_VERSION}, got {version}"

    authored = load_authored(authored_path)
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
    modes = ("source",) if phase == "extract" else ("target", "repeat", "moved")
    direction_probes = {}

    for width, height in VIEWPORTS:
        case = out / f"{width}-{scale}"
        case.mkdir(parents=True, exist_ok=True)
        for mode in modes:
            builder = Gtk.Builder.new_from_file(str(HERE / "source.ui"))
            if mode == "source":
                view = builder.get_object("inline-view")
                assert not view.get_editable()
                assert not view.get_cursor_visible()
                anchors = populate_authored_text_view(
                    view,
                    authored,
                    builder.get_object,
                    Gtk.TextDirection.LTR,
                    Gtk.TextDirection.RTL,
                )
            else:
                lowered = json.loads((case / "lowered.json").read_text(encoding="utf-8"))
                plan = lowered[mode]
                view = _new_independent_text_view(Gtk)
                anchors = realize_into_text_view(
                    view,
                    plan,
                    lambda widget_id, b=builder: None if widget_id == "inline-view" else b.get_object(widget_id),
                    Gtk.TextDirection.LTR,
                    Gtk.TextDirection.RTL,
                )

            assert len(anchors) == 1
            anchor_info = anchors[0]
            chip = anchor_info["widget_obj"]

            window = Gtk.Window(decorated=False, resizable=False)
            window.set_default_size(width, height)
            window.set_child(view)
            window.present()

            chip_bounds = _wait_for_stable_anchor(GLib, window, chip, width, height)
            assert window.get_scale_factor() == scale

            extracted = extract_from_text_view(
                view,
                Gtk.TextDirection.LTR,
                Gtk.TextDirection.RTL,
                none_value=Gtk.TextDirection.NONE,
                default_direction=Gtk.Widget.get_default_direction(),
            )
            assert len(extracted["anchors"]) == 1
            anchor_info = extracted["anchors"][0]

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

            buf = view.get_buffer()
            anchor_iter = buf.get_iter_at_child_anchor(anchor_info["anchor"])
            iter_rect = view.get_iter_location(anchor_iter)
            iter_wx, iter_wy = view.buffer_to_window_coords(
                Gtk.TextWindowType.WIDGET,
                int(iter_rect.x),
                int(iter_rect.y),
            )
            char_locations = measure_char_locations(view, Gtk.TextWindowType.WIDGET)
            run_visual_bounds, measured_visual_order = summarize_visual_runs(
                extracted["values"]["runs"],
                char_locations,
                {anchor_info["widget"]: chip_bounds},
            )
            direction_info = _inspect_live_direction(view, extracted, Gtk, Pango)
            view_bounds = _read_bounds(view, window)

            # Read the root drawable before asking GSK for a separate offscreen snapshot.
            window.get_display().sync()
            xid = GdkX11.X11Surface.get_xid(window.get_surface())
            xwd = subprocess.check_output(["xwd", "-silent", "-nobdrs", "-screen", "-id", hex(xid)])
            (case / f"{mode}.xwd.gz").write_bytes(gzip.compress(xwd, mtime=0))
            snap = snapshot_window(window, str(case / f"{mode}.png"))
            assert [snap["width"], snap["height"]] == [width * scale, height * scale]

            pango_font = view.get_pango_context().get_font_description()
            record = {
                "gtk": version,
                "backend": os.environ.get("GDK_BACKEND"),
                "mode": mode,
                "direction": extracted["values"]["direction"],
                "directionInfo": direction_info,
                "bufferText": extracted["bufferText"],
                "bufferCharCount": len(extracted["bufferText"]),
                "liveRuns": extracted["values"]["runs"],
                "anchorWidget": anchor_info["widget"],
                "anchorOffset": int(anchor_iter.get_offset()),
                "iterLocation": [
                    int(iter_rect.x),
                    int(iter_rect.y),
                    int(iter_rect.width),
                    int(iter_rect.height),
                ],
                "iterWindowLocation": [
                    int(iter_wx),
                    int(iter_wy),
                    int(iter_rect.width),
                    int(iter_rect.height),
                ],
                "bounds": {anchor_info["widget"]: chip_bounds},
                "viewBounds": view_bounds,
                "charLocations": char_locations,
                "runVisualBounds": run_visual_bounds,
                "measuredVisualOrder": measured_visual_order,
                "pangoFont": pango_font.to_string() if pango_font else None,
                "linked": linked,
                "capture": snap,
                "x11": {"xid": hex(xid), "xwdSha256": hashlib.sha256(xwd).hexdigest()},
            }
            (case / f"{mode}.json").write_text(
                json.dumps(record, indent=2, ensure_ascii=False) + "\n",
                encoding="utf-8",
            )
            window.destroy()

        if phase == "extract" and scale == 1 and authored["direction"] == "rtl":
            direction_probes[f"{width}-{scale}"] = _run_direction_control_probe(
                Gtk, GLib, Pango, authored, width, height
            )

    if direction_probes:
        (out / "direction-probe.json").write_text(
            json.dumps(
                {"gtk": version, "scale": scale, "cases": direction_probes},
                indent=2,
                ensure_ascii=False,
            )
            + "\n",
            encoding="utf-8",
        )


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
