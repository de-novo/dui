#!/usr/bin/env python3
"""Capture authored standalone GtkText widgets or independently realize lowered control.edit plans.

Opt-in GTK 4.24.1 experiment. Uses standalone Gtk.Text (never Gtk.Entry or drawn
substitution), reads live value/placeholder/sensitivity/editable/focus/selection/caret
state and allocation, and captures stable raw mapped-window X11 XWD + GSK Cairo PNG.
Pure extraction/realization helpers are importable without GTK.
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
    "empty-source",
)
REALIZE_MODES = (
    "target",
    "repeat",
    "value-changed",
    "empty-target",
    "hint-changed-empty",
    "hint-changed-populated",
    "disabled-populated",
    "disabled-empty-hint",
    "readonly-editable-false",
    "blank",
    "disabled-blank",
)
PLAN_KEY_BY_MODE = {
    "target": "target",
    "repeat": "repeat",
    "value-changed": "valueChanged",
    "empty-target": "emptyTarget",
    "hint-changed-empty": "hintChangedEmpty",
    "hint-changed-populated": "hintChangedPopulated",
    "disabled-populated": "disabledPopulated",
    "disabled-empty-hint": "disabledEmptyHint",
    "readonly-editable-false": "readonlyEditableFalse",
    "blank": "blank",
    "disabled-blank": "disabledBlank",
}

STATE_FLAG_SPECS = (
    ("ACTIVE", "active"),
    ("PRELIGHT", "prelight"),
    ("SELECTED", "selected"),
    ("INSENSITIVE", "insensitive"),
    ("INCONSISTENT", "inconsistent"),
    ("FOCUSED", "focused"),
    ("BACKDROP", "backdrop"),
    ("DIR_LTR", "dir-ltr"),
    ("DIR_RTL", "dir-rtl"),
    ("LINK", "link"),
    ("VISITED", "visited"),
    ("CHECKED", "checked"),
    ("DROP_ACTIVE", "drop-active"),
    ("FOCUS_VISIBLE", "focus-visible"),
    ("FOCUS_WITHIN", "focus-within"),
)


def _clean_float(value):
    num = round(float(value), 4)
    if num.is_integer():
        return int(num)
    return num


def load_authored(path=None):
    target = Path(path) if path is not None else HERE / "authored.json"
    data = json.loads(target.read_text(encoding="utf-8"))
    if data.get("meaning") != "control.edit":
        raise ValueError(f"invalid authored meaning: {data.get('meaning')!r}")
    if data.get("sourceOperation") != "Gtk.Text":
        raise ValueError(f"invalid sourceOperation: {data.get('sourceOperation')!r}")
    if data.get("targetOperation") != "single-line-text":
        raise ValueError(f"invalid targetOperation: {data.get('targetOperation')!r}")
    box = (data.get("presentation") or {}).get("box") or {}
    if int(box.get("width", 0)) <= 0 or int(box.get("height", 0)) <= 0:
        raise ValueError("presentation.box width/height must be positive")
    for key in ("primary", "empty"):
        spec = data.get(key) or {}
        if not isinstance(spec.get("value"), str):
            raise ValueError(f"authored.{key}.value must be a string")
        if not isinstance(spec.get("hint"), str):
            raise ValueError(f"authored.{key}.hint must be a string")
        if not isinstance(spec.get("enabled"), bool):
            raise ValueError(f"authored.{key}.enabled must be a bool")
    if not data["primary"]["value"]:
        raise ValueError("authored.primary.value must be non-empty")
    if data["empty"]["value"] != "":
        raise ValueError("authored.empty.value must be empty")
    if not data["empty"]["hint"]:
        raise ValueError("authored.empty.hint must be non-empty")
    return data


def parse_source_ui(path=None):
    target = Path(path) if path is not None else HERE / "source.ui"
    root = ET.fromstring(target.read_text(encoding="utf-8"))
    if root.tag != "interface":
        raise ValueError(f"expected <interface> root, got <{root.tag}>")
    objects = {}
    for obj in root.findall("object"):
        obj_id = obj.attrib.get("id")
        obj_class = obj.attrib.get("class")
        if not obj_id or not obj_class:
            raise ValueError("every top-level <object> in source.ui needs class and id")
        props = {prop.attrib["name"]: (prop.text or "") for prop in obj.findall("property")}
        objects[obj_id] = {"class": obj_class, "properties": props}
    return objects


def build_css(authored):
    pres = authored["presentation"]
    bg = pres["background"]
    pad = int(pres["stagePadding"])
    bw = int(pres["borderWidth"])
    pv = int(pres["paddingVertical"])
    ph = int(pres["paddingHorizontal"])
    family = pres["fontFamily"]
    size_px = int(pres["fontSizePx"])
    return " ".join([
        "window, box {"
        f" background-color: {bg};"
        " padding: 0; margin: 0; border: none; border-radius: 0;"
        " box-shadow: none; outline: none; min-width: 0; min-height: 0;"
        " transition: none; animation: none; }",
        f"#stage {{ padding: {pad}px; }}",
        "text {"
        f" background-color: {pres['enabledFill']};"
        " background-image: none;"
        f" color: {pres['enabledTextColor']};"
        f" caret-color: {pres['caretSentinelColor']};"
        f' font-family: "{family}"; font-size: {size_px}px;'
        " font-weight: 400; font-style: normal;"
        f" padding: {pv}px {ph}px; margin: 0;"
        f" border: {bw}px solid {pres['enabledBorder']}; border-radius: 0;"
        " box-shadow: none; outline: none; min-width: 0; min-height: 0;"
        " opacity: 1; filter: none; transition: none; animation: none; }",
        "text > placeholder {"
        f" color: {pres['enabledPlaceholderColor']};"
        " background-color: transparent; opacity: 1; filter: none; }",
        "text:disabled {"
        f" background-color: {pres['disabledFill']};"
        " background-image: none;"
        f" color: {pres['disabledTextColor']};"
        f" border: {bw}px solid {pres['disabledBorder']};"
        " opacity: 1; filter: none; }",
        "text:disabled > placeholder {"
        f" color: {pres['disabledPlaceholderColor']};"
        " background-color: transparent; opacity: 1; filter: none; }",
        "text > selection, text:focus > selection {"
        f" background-color: {pres['selectionSentinelColor']};"
        " color: #ffffff; }",
    ])


def decode_state_flags(flags, state_flags_enum):
    active = []
    int_flags = int(flags)
    for attr, nick in STATE_FLAG_SPECS:
        member = getattr(state_flags_enum, attr, None)
        if member is not None and (int_flags & int(member)):
            active.append(nick)
    return sorted(active)


def _graphene_rect_to_list(rect):
    if hasattr(rect, "get_x"):
        return [
            _clean_float(rect.get_x()),
            _clean_float(rect.get_y()),
            _clean_float(rect.get_width()),
            _clean_float(rect.get_height()),
        ]
    return [
        _clean_float(rect.origin.x),
        _clean_float(rect.origin.y),
        _clean_float(rect.size.width),
        _clean_float(rect.size.height),
    ]


def _pango_rect_to_list(rect):
    return [int(rect.x), int(rect.y), int(rect.width), int(rect.height)]


def read_selection(widget):
    raw = widget.get_selection_bounds()
    if isinstance(raw, tuple) and len(raw) >= 3:
        return {"hasSelection": bool(raw[0]), "start": int(raw[1]), "end": int(raw[2])}
    return {"hasSelection": bool(raw), "start": 0, "end": 0}


def read_cursor_extents(widget, text_value):
    if not hasattr(widget, "compute_cursor_extents"):
        return None
    n = len(text_value)
    start_strong, _ = widget.compute_cursor_extents(0)
    end_strong, _ = widget.compute_cursor_extents(n)
    start_rect = _graphene_rect_to_list(start_strong)
    end_rect = _graphene_rect_to_list(end_strong)
    positions = []
    for idx in range(n + 1):
        strong, _ = widget.compute_cursor_extents(idx)
        positions.append(_graphene_rect_to_list(strong))
    return {
        "start": start_rect,
        "end": end_rect,
        "advancePx": _clean_float(end_rect[0] - start_rect[0]),
        "positions": positions,
    }


def read_reference_placeholder_extents(widget, hint):
    if not hint or not hasattr(widget, "create_pango_layout"):
        return None
    layout = widget.create_pango_layout(hint)
    if layout is None:
        return None
    ink, logical = layout.get_pixel_extents()
    return {
        "ink": _pango_rect_to_list(ink),
        "logical": _pango_rect_to_list(logical),
    }


def extract_from_text_widget(
    widget,
    text_cls,
    entry_cls,
    state_flags_enum,
    window=None,
    settings_snapshot=None,
    initial_focus_widget=None,
):
    """Extract value, hint, enabled, and full standalone GtkText widget state."""
    if not isinstance(widget, text_cls):
        raise TypeError(f"expected standalone Gtk.Text, got {type(widget).__name__}")
    if entry_cls is not None and isinstance(widget, entry_cls):
        raise TypeError("Gtk.Entry is forbidden; must use standalone Gtk.Text")

    value = widget.get_text()
    if not isinstance(value, str):
        raise RuntimeError(f"GtkText.get_text() returned non-string: {value!r}")
    placeholder_raw = widget.get_placeholder_text()
    hint = "" if placeholder_raw is None else str(placeholder_raw)
    sensitive = bool(widget.get_sensitive())
    is_sensitive = bool(widget.is_sensitive())
    editable = bool(widget.get_editable())

    buffer_obj = widget.get_buffer() if hasattr(widget, "get_buffer") else None
    buffer_text = buffer_obj.get_text() if buffer_obj is not None else None
    buffer_length = int(buffer_obj.get_length()) if buffer_obj is not None else None
    if buffer_text is not None and buffer_text != value:
        raise RuntimeError(f"GtkEntryBuffer text {buffer_text!r} != GtkText.get_text() {value!r}")

    state_flags = decode_state_flags(widget.get_state_flags(), state_flags_enum)
    has_insensitive_flag = "insensitive" in state_flags
    has_focused_flag = "focused" in state_flags

    has_focus = bool(widget.has_focus())
    is_focus = bool(widget.is_focus())
    focusable = bool(widget.get_focusable())
    can_focus = bool(widget.get_can_focus())
    selection = read_selection(widget)
    cursor_position = int(widget.get_position())
    keynav_use_caret = bool((settings_snapshot or {}).get("gtkKeynavUseCaret", False))
    caret_expected_visible = bool(has_focus and (editable or keynav_use_caret))

    window_focus_name = None
    window_is_active = None
    if window is not None:
        window_is_active = bool(window.is_active()) if hasattr(window, "is_active") else None
        focused_widget = window.get_focus() if hasattr(window, "get_focus") else None
        if focused_widget is not None:
            window_focus_name = focused_widget.get_name() or type(focused_widget).__name__

    child_widget_types = []
    if hasattr(widget, "get_first_child"):
        child = widget.get_first_child()
        while child is not None:
            gtype = getattr(child, "__gtype__", None)
            child_widget_types.append(getattr(gtype, "name", type(child).__name__))
            child = child.get_next_sibling()

    gtype = getattr(widget, "__gtype__", None)
    widget_gtype = getattr(gtype, "name", type(widget).__name__)
    css_name = widget.get_css_name() if hasattr(widget, "get_css_name") else None
    css_classes = sorted(list(widget.get_css_classes())) if hasattr(widget, "get_css_classes") else []
    input_purpose_obj = widget.get_input_purpose() if hasattr(widget, "get_input_purpose") else None
    input_purpose = getattr(input_purpose_obj, "value_nick", str(input_purpose_obj)) if input_purpose_obj is not None else None
    input_hints_obj = widget.get_input_hints() if hasattr(widget, "get_input_hints") else None
    input_hints = int(input_hints_obj) if input_hints_obj is not None else None

    values = {
        "value": value,
        "hint": hint,
        "enabled": sensitive,
    }
    return {
        "operation": "Gtk.Text",
        "values": values,
        "textState": {
            "widgetClass": type(widget).__name__,
            "widgetGType": widget_gtype,
            "isGtkEntry": bool(entry_cls is not None and isinstance(widget, entry_cls)),
            "cssName": css_name,
            "cssClasses": css_classes,
            "childWidgetTypes": child_widget_types,
            "bufferType": type(buffer_obj).__name__ if buffer_obj is not None else None,
            "bufferText": buffer_text,
            "bufferLength": buffer_length,
            "textLength": int(widget.get_text_length()) if hasattr(widget, "get_text_length") else len(value),
            "value": value,
            "placeholderTextRaw": placeholder_raw,
            "hint": hint,
            "sensitive": sensitive,
            "isSensitive": is_sensitive,
            "editable": editable,
            "focusable": focusable,
            "canFocus": can_focus,
            "hasFocus": has_focus,
            "isFocus": is_focus,
            "stateFlags": state_flags,
            "hasInsensitiveFlag": has_insensitive_flag,
            "hasFocusedFlag": has_focused_flag,
            "windowIsActive": window_is_active,
            "initialFocusWidget": initial_focus_widget,
            "windowFocusWidget": window_focus_name,
            "selection": selection,
            "cursorPosition": cursor_position,
            "caretExpectedVisible": caret_expected_visible,
            "visibility": bool(widget.get_visibility()) if hasattr(widget, "get_visibility") else True,
            "overwriteMode": bool(widget.get_overwrite_mode()) if hasattr(widget, "get_overwrite_mode") else False,
            "maxLength": int(widget.get_max_length()) if hasattr(widget, "get_max_length") else 0,
            "widthChars": int(widget.get_width_chars()) if hasattr(widget, "get_width_chars") else -1,
            "xalign": _clean_float(widget.get_alignment()) if hasattr(widget, "get_alignment") else 0,
            "propagateTextWidth": bool(widget.get_propagate_text_width()) if hasattr(widget, "get_propagate_text_width") else False,
            "truncateMultiline": bool(widget.get_truncate_multiline()) if hasattr(widget, "get_truncate_multiline") else False,
            "inputPurpose": input_purpose,
            "inputHints": input_hints,
            "imModule": widget.get_im_module() if hasattr(widget, "get_im_module") else None,
            "settings": dict(settings_snapshot) if settings_snapshot is not None else None,
            "cursorExtents": read_cursor_extents(widget, value),
            "referencePlaceholderExtents": read_reference_placeholder_extents(widget, hint),
        },
    }


def realize_into_text_widget(widget, plan, text_cls, entry_cls):
    """Configure a fresh standalone GtkText solely from a lowered single-line-text plan."""
    if not isinstance(widget, text_cls):
        raise TypeError(f"expected standalone Gtk.Text, got {type(widget).__name__}")
    if entry_cls is not None and isinstance(widget, entry_cls):
        raise TypeError("Gtk.Entry is forbidden; must use standalone Gtk.Text")
    if plan.get("operation") != "single-line-text":
        raise ValueError(f"expected single-line-text operation, got {plan.get('operation')!r}")

    fields = plan.get("fields") or {}
    value = fields.get("value")
    hint = fields.get("hint")
    enabled = fields.get("enabled")
    if not isinstance(value, str) or "\n" in value or "\r" in value:
        raise ValueError(f"lowered plan value must be a single-line string, got {value!r}")
    if not isinstance(hint, str) or "\n" in hint or "\r" in hint:
        raise ValueError(f"lowered plan hint must be a single-line string, got {hint!r}")
    if not isinstance(enabled, bool):
        raise ValueError(f"lowered plan enabled must be a bool, got {enabled!r}")

    platform_fields = plan.get("platformFields") or {}
    editable = platform_fields.get("editable", True)
    if not isinstance(editable, bool):
        raise ValueError(f"lowered plan platformFields.editable must be bool, got {editable!r}")

    widget.set_text(value)
    widget.set_placeholder_text(hint if hint else None)
    widget.set_sensitive(enabled)
    widget.set_editable(editable)
    widget.select_region(0, 0)
    widget.set_position(0)

    return {
        "appliedFields": {
            "value": value,
            "hint": hint,
            "enabled": enabled,
        },
        "appliedPlatformFields": {
            "editable": editable,
        },
    }


def read_widget_measure(widget, horizontal_value, vertical_value):
    h_res = tuple(widget.measure(horizontal_value, -1))
    v_res = tuple(widget.measure(vertical_value, -1))
    return {
        "horizontal": {"min": int(h_res[0]), "nat": int(h_res[1])},
        "vertical": {"min": int(v_res[0]), "nat": int(v_res[1])},
    }


def linked_runtime():
    rows = []
    seen = set()
    interesting = (
        "libgtk-4",
        "libglib-2.0",
        "libgobject-2.0",
        "libgio-2.0",
        "libpango",
        "libharfbuzz",
        "libfreetype",
        "libpng",
        "libcairo.so",
        "libpixman",
    )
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
    return _graphene_rect_to_list(rect)


def _wait_for_stable_text_widget(
    GLib,
    Gtk,
    window,
    stage,
    text_widget,
    width,
    height,
    expected_box,
    expected_sensitive,
    min_elapsed_s=0.14,
    timeout_s=4.0,
):
    ctx = GLib.MainContext.default()
    start = time.monotonic()
    deadline = start + timeout_s
    last = None
    stable_ticks = 0
    initial_focus_widget = None
    recorded_initial_focus = False

    while time.monotonic() < deadline:
        while ctx.pending():
            ctx.iteration(False)

        if not recorded_initial_focus and window.get_width() == width and window.get_height() == height:
            focused = window.get_focus()
            initial_focus_widget = (
                (focused.get_name() or type(focused).__name__) if focused is not None else None
            )
            recorded_initial_focus = True

        # Ensure deterministic unfocused, unselected, caret-free capture state across all modes.
        sel = read_selection(text_widget)
        if window.get_focus() is not None or text_widget.has_focus() or text_widget.is_focus() or sel["hasSelection"]:
            window.set_focus(None)
            if hasattr(window, "set_focus_visible"):
                window.set_focus_visible(False)
            text_widget.select_region(0, 0)
            text_widget.set_position(0)
            window.queue_draw()
            last = None
            stable_ticks = 0
            time.sleep(0.025)
            continue

        stage_bounds = _read_bounds(stage, window)
        text_bounds = _read_bounds(text_widget, window)
        text_measure = read_widget_measure(text_widget, Gtk.Orientation.HORIZONTAL, Gtk.Orientation.VERTICAL)
        flags = decode_state_flags(text_widget.get_state_flags(), Gtk.StateFlags)
        has_insensitive = "insensitive" in flags
        has_focused = "focused" in flags

        ready = (
            window.get_width() == width
            and window.get_height() == height
            and stage_bounds == [0, 0, width, height]
            and text_bounds == expected_box
            and window.get_focus() is None
            and not text_widget.has_focus()
            and not text_widget.is_focus()
            and not has_focused
            and has_insensitive == (not expected_sensitive)
            and not sel["hasSelection"]
        )
        if ready:
            snapshot = (
                tuple(stage_bounds),
                tuple(text_bounds),
                text_measure["horizontal"]["min"],
                text_measure["horizontal"]["nat"],
                text_measure["vertical"]["min"],
                text_measure["vertical"]["nat"],
                tuple(flags),
            )
            if snapshot == last:
                stable_ticks += 1
                if stable_ticks >= 5 and (time.monotonic() - start) >= min_elapsed_s:
                    return stage_bounds, text_bounds, text_measure, initial_focus_widget
            else:
                last = snapshot
                stable_ticks = 0
        time.sleep(0.025)
    raise RuntimeError(
        f"GtkText layout failed to stabilize before timeout "
        f"(last={last}, stage={stage_bounds}, text={text_bounds}, focus={window.get_focus()})"
    )


def _new_stage_box(Gtk):
    stage = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    stage.set_name("stage")
    stage.set_halign(Gtk.Align.FILL)
    stage.set_valign(Gtk.Align.FILL)
    stage.set_hexpand(True)
    stage.set_vexpand(True)
    return stage


def _new_independent_text_widget(Gtk, name, pres):
    widget = Gtk.Text()
    widget.set_name(f"realized-{name}")
    widget.set_size_request(int(pres["box"]["width"]), int(pres["box"]["height"]))
    widget.set_width_chars(int(pres["widthChars"]))
    widget.set_propagate_text_width(False)
    widget.set_truncate_multiline(True)
    widget.set_alignment(float(pres["xalign"]))
    widget.set_halign(Gtk.Align.START)
    widget.set_valign(Gtk.Align.START)
    widget.set_hexpand(False)
    widget.set_vexpand(False)
    widget.set_focusable(True)
    widget.set_can_focus(True)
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

    settings = Gtk.Settings.get_default()
    if settings is not None:
        settings.set_property("gtk-cursor-blink", False)
        settings.set_property("gtk-entry-select-on-focus", False)
        settings.set_property("gtk-keynav-use-caret", False)
        settings_snapshot = {
            "gtkCursorBlink": bool(settings.get_property("gtk-cursor-blink")),
            "gtkEntrySelectOnFocus": bool(settings.get_property("gtk-entry-select-on-focus")),
            "gtkKeynavUseCaret": bool(settings.get_property("gtk-keynav-use-caret")),
        }
    else:
        settings_snapshot = {
            "gtkCursorBlink": None,
            "gtkEntrySelectOnFocus": None,
            "gtkKeynavUseCaret": None,
        }

    authored = load_authored(authored_path)
    pres = authored["presentation"]
    pad = _clean_float(pres["stagePadding"])
    box_w = _clean_float(pres["box"]["width"])
    box_h = _clean_float(pres["box"]["height"])
    expected_box = [pad, pad, box_w, box_h]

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

    extract_ids = {
        "source": (authored["primaryWidgetId"], "read.json"),
        "empty-source": (authored["emptyWidgetId"], "read-empty.json"),
    }

    for width, height in VIEWPORTS:
        case = out / f"{width}-{scale}"
        case.mkdir(parents=True, exist_ok=True)
        for mode in modes:
            if phase == "extract":
                widget_id, read_name = extract_ids[mode]
                builder = Gtk.Builder.new_from_file(str(HERE / "source.ui"))
                text_widget = builder.get_object(widget_id)
                assert text_widget is not None, f"missing authored widget {widget_id}"
                assert isinstance(text_widget, Gtk.Text), f"authored widget must be Gtk.Text, got {type(text_widget)}"
                assert not isinstance(text_widget, Gtk.Entry), "authored widget must not be Gtk.Entry"
                expected_sensitive = bool(text_widget.get_sensitive())
            else:
                lowered = json.loads((case / "lowered.json").read_text(encoding="utf-8"))
                plan = lowered[PLAN_KEY_BY_MODE[mode]]
                text_widget = _new_independent_text_widget(Gtk, mode, pres)
                realize_into_text_widget(text_widget, plan, Gtk.Text, Gtk.Entry)
                expected_sensitive = bool(plan["fields"]["enabled"])

            stage = _new_stage_box(Gtk)
            stage.append(text_widget)
            window = Gtk.Window(decorated=False, resizable=False)
            window.set_default_size(width, height)
            window.set_child(stage)
            if hasattr(window, "set_focus_visible"):
                window.set_focus_visible(False)
            window.present()
            initial_present_focus = window.get_focus()
            initial_present_focus_name = (
                (initial_present_focus.get_name() or type(initial_present_focus).__name__)
                if initial_present_focus is not None
                else None
            )
            window.set_focus(None)

            stage_bounds, text_bounds, text_measure, loop_initial_focus = _wait_for_stable_text_widget(
                GLib,
                Gtk,
                window,
                stage,
                text_widget,
                width,
                height,
                expected_box=expected_box,
                expected_sensitive=expected_sensitive,
                min_elapsed_s=0.14,
            )
            initial_focus_widget = initial_present_focus_name or loop_initial_focus

            assert window.get_scale_factor() == scale

            extracted = extract_from_text_widget(
                text_widget,
                Gtk.Text,
                Gtk.Entry,
                Gtk.StateFlags,
                window=window,
                settings_snapshot=settings_snapshot,
                initial_focus_widget=initial_focus_widget,
            )
            if phase == "extract":
                _, read_name = extract_ids[mode]
                (case / read_name).write_text(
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
                "extractedValues": extracted["values"],
                "textState": extracted["textState"],
                "stageBounds": stage_bounds,
                "textBounds": text_bounds,
                "textMeasure": text_measure,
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
