#!/usr/bin/env python3
"""Capture authored native GtkListView or independently realize lowered list.items plans.

Opt-in GTK 4.24.1 experiment. Uses native Gtk.ListView + GtkSelectionModel (GtkNoSelection)
+ Gtk.SignalListItemFactory (never GtkListBox, GtkColumnView, GtkGridView, GtkBox, or a
drawn substitution), extracts actual bound text, data-derived logical keys (never row
position), row order, and live bounds, captures raw mapped-window X11 XWD + GSK Cairo PNG,
and observes live in-place Gio.ListStore.splice reorder to distinguish GTK row widget
reuse/lifecycle from logical item keys. Pure helpers are importable without GTK.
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

EXTRACT_MODES = ("source",)
REALIZE_MODES = (
    "target",
    "repeat",
    "reordered",
    "live-reordered",
    "rekeyed",
    "empty",
)
ALL_MODES = EXTRACT_MODES + REALIZE_MODES

PLAN_KEY_BY_MODE = {
    "target": "target",
    "repeat": "repeat",
    "reordered": "reordered",
    "live-reordered": "target",
    "rekeyed": "rekeyed",
    "empty": "empty",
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
    if data.get("meaning") != "list.items":
        raise ValueError(f"invalid authored meaning: {data.get('meaning')!r}")
    if data.get("sourceOperation") != "Gtk.ListView":
        raise ValueError(f"invalid sourceOperation: {data.get('sourceOperation')!r}")
    if data.get("targetOperation") != "list-rows":
        raise ValueError(f"invalid targetOperation: {data.get('targetOperation')!r}")
    pres = data.get("presentation") or {}
    box = pres.get("box") or {}
    if int(box.get("width", 0)) <= 0 or int(box.get("height", 0)) <= 0:
        raise ValueError("presentation.box width/height must be positive")
    primary = data.get("primary") or {}
    items = primary.get("items")
    keys = primary.get("keys")
    if not isinstance(items, list) or not isinstance(keys, list) or len(items) < 2 or len(items) != len(keys):
        raise ValueError("authored.primary must define matching items and keys lists with >= 2 rows")
    if len(set(keys)) != len(keys):
        raise ValueError("authored.primary.keys must be unique")
    controls = data.get("controls") or {}
    perm = controls.get("reorderPermutation")
    swap = controls.get("reorderSwapIndices")
    if not isinstance(perm, list) or sorted(perm) != list(range(len(items))):
        raise ValueError("controls.reorderPermutation must be a valid permutation")
    if not isinstance(swap, list) or len(swap) != 2 or swap[0] == swap[1]:
        raise ValueError("controls.reorderSwapIndices must name two distinct indices")
    return data


def parse_source_record(raw, separator="|"):
    if not isinstance(raw, str) or separator not in raw:
        raise ValueError(f"source record must contain separator {separator!r}: {raw!r}")
    key, label = raw.split(separator, 1)
    if not key or not label:
        raise ValueError(f"source record must have non-empty key and label: {raw!r}")
    if "\n" in key or "\r" in key or "\n" in label or "\r" in label:
        raise ValueError(f"source record key/label must be single-line: {raw!r}")
    return key, label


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
        items_el = obj.find("items")
        items = [item.text or "" for item in items_el.findall("item")] if items_el is not None else None
        objects[obj_id] = {"class": obj_class, "properties": props, "items": items}
    return objects


def build_css(authored):
    pres = authored["presentation"]
    bg = pres["background"]
    pad = int(pres["stagePadding"])
    bw = int(pres["borderWidth"])
    row_h = int(pres["rowHeight"])
    row_ph = int(pres["rowPaddingHorizontal"])
    family = pres["fontFamily"]
    size_px = int(pres["fontSizePx"])
    sentinel = pres["activeSentinelColor"]
    return " ".join([
        "window, box {"
        f" background-color: {bg};"
        " padding: 0; margin: 0; border: none; border-radius: 0;"
        " box-shadow: none; outline: none; min-width: 0; min-height: 0;"
        " transition: none; animation: none; }",
        f"#stage {{ padding: {pad}px; }}",
        "listview, listview.view {"
        f" background-color: {pres['listFill']};"
        " background-image: none;"
        f" color: {pres['textColor']};"
        " padding: 0; margin: 0;"
        f" border: {bw}px solid {pres['listBorder']}; border-radius: 0;"
        " box-shadow: none; outline: none; outline-width: 0; outline-offset: 0;"
        " min-width: 0; min-height: 0;"
        " opacity: 1; filter: none; transition: none; animation: none; }",
        "listview > row {"
        f" background-color: {pres['listFill']};"
        " background-image: none;"
        f" color: {pres['textColor']};"
        f" padding: 0 {row_ph}px; margin: 0;"
        " border: none; border-radius: 0;"
        " box-shadow: none; outline: none; outline-width: 0; outline-offset: 0;"
        f" min-width: 0; min-height: {row_h}px;"
        " opacity: 1; filter: none; transition: none; animation: none; }",
        "listview > row > label {"
        f" color: {pres['textColor']};"
        " background-color: transparent; background-image: none;"
        f' font-family: "{family}"; font-size: {size_px}px;'
        " font-weight: 400; font-style: normal;"
        " text-shadow: none; -gtk-icon-shadow: none;"
        " padding: 0; margin: 0; border: none; border-radius: 0;"
        " box-shadow: none; outline: none;"
        f" min-width: 0; min-height: {row_h}px;"
        " opacity: 1; filter: none; transition: none; animation: none; }",
        "listview:focus, listview:focus-visible,"
        " listview > row:selected, listview > row:focus, listview > row:focus-visible,"
        " listview > row:active, listview > row:hover {"
        f" background-color: {sentinel};"
        f" border-color: {sentinel};"
        " outline: none; }",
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


def _read_bounds(widget, window):
    if widget is None or window is None or not hasattr(widget, "compute_bounds"):
        return None
    result = widget.compute_bounds(window)
    if isinstance(result, tuple):
        ok, rect = result[0], result[1]
    else:
        ok, rect = True, result
    if not ok:
        return None
    return _graphene_rect_to_list(rect)


def read_child_label_layout(child):
    if child is None or not hasattr(child, "get_layout"):
        return None
    layout = child.get_layout()
    if layout is None:
        return None
    ink, logical = layout.get_pixel_extents()
    offsets = list(child.get_layout_offsets()) if hasattr(child, "get_layout_offsets") else [0, 0]
    return {
        "ink": _pango_rect_to_list(ink),
        "logical": _pango_rect_to_list(logical),
        "offsets": [int(offsets[0]), int(offsets[1])],
    }


def _check_plain_list_view(widget, list_view_cls, forbidden_classes):
    if not isinstance(widget, list_view_cls):
        raise TypeError(f"expected native Gtk.ListView, got {type(widget).__name__}")
    for forbidden in forbidden_classes or ():
        if forbidden is not None and isinstance(widget, forbidden):
            raise TypeError(f"class {type(widget).__name__} is forbidden; must use native Gtk.ListView")


def read_model_item_record(obj, separator="|", string_obj_ids=None):
    """Read logical key and display label from actual live model item data (never row position)."""
    if obj is None:
        raise RuntimeError("list model item is None")
    props = getattr(obj, "props", None)
    if props is not None and hasattr(props, "item_key") and hasattr(props, "item_label"):
        key = str(props.item_key)
        label = str(props.item_label)
        instance_id = str(getattr(props, "instance_id", ""))
        if not key or not label:
            raise RuntimeError(f"DuiListItem missing key/label: key={key!r}, label={label!r}")
        return {
            "key": key,
            "label": label,
            "modelObjectId": instance_id or None,
            "keySource": "model-gobject-property",
        }
    if hasattr(obj, "item_key") and hasattr(obj, "item_label"):
        key = str(obj.item_key)
        label = str(obj.item_label)
        instance_id = str(getattr(obj, "instance_id", ""))
        if not key or not label:
            raise RuntimeError(f"item missing key/label: key={key!r}, label={label!r}")
        return {
            "key": key,
            "label": label,
            "modelObjectId": instance_id or None,
            "keySource": "model-gobject-property",
        }
    if hasattr(obj, "get_string"):
        raw = obj.get_string()
        key, label = parse_source_record(raw, separator=separator)
        obj_id = None
        if string_obj_ids is not None:
            token = hash(obj)
            if token not in string_obj_ids:
                string_obj_ids[token] = f"string-obj-{len(string_obj_ids) + 1}"
            obj_id = string_obj_ids[token]
        return {
            "key": key,
            "label": label,
            "modelObjectId": obj_id,
            "keySource": "model-string-record",
        }
    raise TypeError(f"unsupported model item type: {type(obj).__name__}")


def create_factory_tracker(make_label_fn, separator="|"):
    """Track GtkSignalListItemFactory lifecycle (setup/bind/unbind/teardown/notify::position) cleanly."""
    tracker = {
        "seq": 0,
        "widgetSeq": 0,
        "setupCount": 0,
        "bindCount": 0,
        "unbindCount": 0,
        "teardownCount": 0,
        "positionChangedCount": 0,
        "widgets": {},
        "stringObjectIds": {},
        "events": [],
    }

    def on_setup(_factory, list_item):
        tracker["seq"] += 1
        tracker["widgetSeq"] += 1
        tracker["setupCount"] += 1
        widget_id = f"row-widget-{tracker['widgetSeq']}"
        list_item_id = f"list-item-{tracker['widgetSeq']}"
        label = make_label_fn(widget_id)
        if hasattr(list_item, "set_selectable"):
            list_item.set_selectable(False)
        if hasattr(list_item, "set_activatable"):
            list_item.set_activatable(False)
        if hasattr(list_item, "set_focusable"):
            list_item.set_focusable(False)
        list_item.set_child(label)
        tracker["widgets"][widget_id] = {
            "rowWidgetId": widget_id,
            "listItemId": list_item_id,
            "setupSeq": tracker["seq"],
            "bindCount": 0,
            "unbindCount": 0,
            "tornDown": False,
            "boundKeysHistory": [],
            "currentKey": None,
            "currentLabel": None,
            "currentModelObjectId": None,
            "currentKeySource": None,
            "currentPosition": None,
        }

        def on_position_notify(li, _pspec):
            child = li.get_child()
            wid = child.get_name() if child is not None else None
            info = tracker["widgets"].get(wid)
            if info is None or info["currentKey"] is None:
                return
            new_pos = int(li.get_position())
            if new_pos < 0 or new_pos >= 0x7FFFFFFF:
                return
            old_pos = info["currentPosition"]
            if new_pos == old_pos:
                return
            tracker["seq"] += 1
            tracker["positionChangedCount"] += 1
            info["currentPosition"] = new_pos
            tracker["events"].append({
                "seq": tracker["seq"],
                "event": "position-changed",
                "rowWidgetId": wid,
                "listItemId": info["listItemId"],
                "position": new_pos,
                "previousPosition": old_pos,
                "itemKey": info["currentKey"],
                "itemLabel": info["currentLabel"],
                "modelObjectId": info["currentModelObjectId"],
                "keySource": info["currentKeySource"],
                "wasWidgetReused": False,
                "previousItemKey": info["currentKey"],
            })

        if hasattr(list_item, "connect"):
            list_item.connect("notify::position", on_position_notify)

        tracker["events"].append({
            "seq": tracker["seq"],
            "event": "setup",
            "rowWidgetId": widget_id,
            "listItemId": list_item_id,
            "position": None,
            "previousPosition": None,
            "itemKey": None,
            "itemLabel": None,
            "modelObjectId": None,
            "keySource": None,
            "wasWidgetReused": False,
            "previousItemKey": None,
        })

    def on_bind(_factory, list_item):
        tracker["seq"] += 1
        tracker["bindCount"] += 1
        label = list_item.get_child()
        widget_id = label.get_name() if label is not None else None
        if widget_id not in tracker["widgets"]:
            raise RuntimeError(f"bind called on untracked row widget: {widget_id!r}")
        info = tracker["widgets"][widget_id]
        obj = list_item.get_item()
        rec = read_model_item_record(obj, separator=separator, string_obj_ids=tracker["stringObjectIds"])
        position = int(list_item.get_position())
        was_reused = info["bindCount"] > 0
        previous_key = info["boundKeysHistory"][-1] if info["boundKeysHistory"] else None

        label.set_text(rec["label"])
        info["bindCount"] += 1
        info["boundKeysHistory"].append(rec["key"])
        info["currentKey"] = rec["key"]
        info["currentLabel"] = rec["label"]
        info["currentModelObjectId"] = rec["modelObjectId"]
        info["currentKeySource"] = rec["keySource"]
        info["currentPosition"] = position

        tracker["events"].append({
            "seq": tracker["seq"],
            "event": "bind",
            "rowWidgetId": widget_id,
            "listItemId": info["listItemId"],
            "position": position,
            "itemKey": rec["key"],
            "itemLabel": rec["label"],
            "modelObjectId": rec["modelObjectId"],
            "keySource": rec["keySource"],
            "wasWidgetReused": was_reused,
            "previousItemKey": previous_key,
        })

    def on_unbind(_factory, list_item):
        tracker["seq"] += 1
        tracker["unbindCount"] += 1
        label = list_item.get_child()
        widget_id = label.get_name() if label is not None else None
        info = tracker["widgets"].get(widget_id)
        prev_key = info["currentKey"] if info else None
        prev_label = info["currentLabel"] if info else None
        prev_obj_id = info["currentModelObjectId"] if info else None
        prev_pos = info["currentPosition"] if info else None
        if label is not None:
            label.set_text("")
        if info is not None:
            info["unbindCount"] += 1
            info["currentKey"] = None
            info["currentLabel"] = None
            info["currentModelObjectId"] = None
            info["currentKeySource"] = None
            info["currentPosition"] = None
        tracker["events"].append({
            "seq": tracker["seq"],
            "event": "unbind",
            "rowWidgetId": widget_id,
            "listItemId": info["listItemId"] if info else None,
            "position": prev_pos,
            "itemKey": prev_key,
            "itemLabel": prev_label,
            "modelObjectId": prev_obj_id,
            "keySource": None,
            "wasWidgetReused": False,
            "previousItemKey": prev_key,
        })

    def on_teardown(_factory, list_item):
        tracker["seq"] += 1
        tracker["teardownCount"] += 1
        label = list_item.get_child()
        widget_id = label.get_name() if label is not None else None
        info = tracker["widgets"].get(widget_id)
        if info is not None:
            info["tornDown"] = True
        tracker["events"].append({
            "seq": tracker["seq"],
            "event": "teardown",
            "rowWidgetId": widget_id,
            "listItemId": info["listItemId"] if info else None,
            "position": None,
            "itemKey": None,
            "itemLabel": None,
            "modelObjectId": None,
            "keySource": None,
            "wasWidgetReused": False,
            "previousItemKey": None,
        })

    def snapshot():
        return {
            "setupCount": tracker["setupCount"],
            "bindCount": tracker["bindCount"],
            "unbindCount": tracker["unbindCount"],
            "teardownCount": tracker["teardownCount"],
            "positionChangedCount": tracker["positionChangedCount"],
            "eventCount": len(tracker["events"]),
            "events": [dict(ev) for ev in tracker["events"]],
            "widgets": {
                wid: {
                    **{k: v for k, v in w.items() if k != "boundKeysHistory"},
                    "boundKeysHistory": list(w["boundKeysHistory"]),
                }
                for wid, w in sorted(tracker["widgets"].items())
            },
        }

    return tracker, {"setup": on_setup, "bind": on_bind, "unbind": on_unbind, "teardown": on_teardown}, snapshot


def _iter_direct_children(widget):
    child = widget.get_first_child() if hasattr(widget, "get_first_child") else None
    while child is not None:
        yield child
        child = child.get_next_sibling() if hasattr(child, "get_next_sibling") else None


def extract_from_list_view(
    list_view,
    list_view_cls,
    forbidden_classes,
    state_flags_enum,
    tracker,
    window=None,
    separator="|",
    initial_focus_widget=None,
):
    """Extract live bound items, data-derived logical keys, row order, and coordinates from GtkListView."""
    _check_plain_list_view(list_view, list_view_cls, forbidden_classes)

    gtype = getattr(list_view, "__gtype__", None)
    widget_gtype = getattr(gtype, "name", type(list_view).__name__)
    css_name = list_view.get_css_name() if hasattr(list_view, "get_css_name") else None
    css_classes = sorted(list(list_view.get_css_classes())) if hasattr(list_view, "get_css_classes") else []
    state_flags = decode_state_flags(list_view.get_state_flags(), state_flags_enum)

    orient_raw = list_view.get_orientation() if hasattr(list_view, "get_orientation") else None
    orient_nick = getattr(orient_raw, "value_nick", None)
    if orient_nick is None:
        orient_nick = str(orient_raw).lower() if orient_raw is not None else None

    model = list_view.get_model() if hasattr(list_view, "get_model") else None
    model_gtype = getattr(getattr(model, "__gtype__", None), "name", type(model).__name__) if model is not None else None
    inner_model = model.get_model() if (model is not None and hasattr(model, "get_model")) else None
    inner_model_gtype = (
        getattr(getattr(inner_model, "__gtype__", None), "name", type(inner_model).__name__)
        if inner_model is not None
        else None
    )
    model_n_items = int(model.get_n_items()) if (model is not None and hasattr(model, "get_n_items")) else 0

    factory = list_view.get_factory() if hasattr(list_view, "get_factory") else None
    factory_gtype = (
        getattr(getattr(factory, "__gtype__", None), "name", type(factory).__name__)
        if factory is not None
        else None
    )

    all_children = list(_iter_direct_children(list_view))
    realized_rows = []
    non_row_visible_children = 0

    for sibling_idx, child in enumerate(all_children):
        c_css = child.get_css_name() if hasattr(child, "get_css_name") else None
        is_vis = bool(child.get_visible()) if hasattr(child, "get_visible") else True
        is_mapped = bool(child.get_mapped()) if hasattr(child, "get_mapped") else True
        if c_css != "row":
            if is_vis and is_mapped:
                non_row_visible_children += 1
            continue
        if not (is_vis and is_mapped):
            continue

        row_gtype = getattr(getattr(child, "__gtype__", None), "name", type(child).__name__)
        row_bounds = _read_bounds(child, window)
        row_flags = decode_state_flags(child.get_state_flags(), state_flags_enum)
        inner = child.get_first_child() if hasattr(child, "get_first_child") else None
        if inner is None:
            raise RuntimeError(f"GtkListView row at sibling {sibling_idx} has no bound child widget")
        inner_gtype = getattr(getattr(inner, "__gtype__", None), "name", type(inner).__name__)
        inner_css = inner.get_css_name() if hasattr(inner, "get_css_name") else None
        widget_id = inner.get_name() if hasattr(inner, "get_name") else None
        bound_text = inner.get_text() if hasattr(inner, "get_text") else None
        child_bounds = _read_bounds(inner, window)
        child_layout = read_child_label_layout(inner)

        w_meta = tracker["widgets"].get(widget_id)
        if w_meta is None or w_meta["currentKey"] is None:
            raise RuntimeError(f"row widget {widget_id!r} missing live factory binding")
        if bound_text != w_meta["currentLabel"]:
            raise RuntimeError(
                f"row widget {widget_id!r} label {bound_text!r} != bound label {w_meta['currentLabel']!r}"
            )

        realized_rows.append({
            "siblingIndex": sibling_idx,
            "position": w_meta["currentPosition"],
            "rowWidgetGType": row_gtype,
            "rowCssName": c_css,
            "rowStateFlags": row_flags,
            "rowBounds": row_bounds,
            "childWidgetGType": inner_gtype,
            "childCssName": inner_css,
            "rowWidgetId": widget_id,
            "listItemId": w_meta["listItemId"],
            "bindCount": w_meta["bindCount"],
            "boundKeysHistory": list(w_meta["boundKeysHistory"]),
            "boundText": bound_text,
            "itemKey": w_meta["currentKey"],
            "modelObjectId": w_meta["currentModelObjectId"],
            "keySource": w_meta["currentKeySource"],
            "childBounds": child_bounds,
            "childLayout": child_layout,
        })

    if non_row_visible_children > 0:
        raise RuntimeError(f"unexpected visible non-row children inside GtkListView: {non_row_visible_children}")

    # Verify visual top-to-bottom order matches sibling order and live model items.
    if len(realized_rows) != model_n_items:
        raise RuntimeError(f"realized row count ({len(realized_rows)}) != model n_items ({model_n_items})")

    visual_sorted = sorted(
        realized_rows,
        key=lambda r: (r["rowBounds"][1] if r["rowBounds"] is not None else r["siblingIndex"], r["siblingIndex"]),
    )
    if [r["rowWidgetId"] for r in visual_sorted] != [r["rowWidgetId"] for r in realized_rows]:
        raise RuntimeError("GtkListView sibling order diverged from visual y-coordinate order")

    for idx, row in enumerate(realized_rows):
        if row["position"] != idx:
            raise RuntimeError(f"row {idx} has mismatched factory position {row['position']!r}")
        model_obj = model.get_item(idx)
        rec = read_model_item_record(model_obj, separator=separator, string_obj_ids=tracker["stringObjectIds"])
        if rec["key"] != row["itemKey"] or rec["label"] != row["boundText"]:
            raise RuntimeError(
                f"row {idx} live model record {rec!r} != bound row ({row['itemKey']!r}, {row['boundText']!r})"
            )

    window_focus_name = None
    window_is_active = None
    if window is not None:
        window_is_active = bool(window.is_active()) if hasattr(window, "is_active") else None
        focused_widget = window.get_focus() if hasattr(window, "get_focus") else None
        if focused_widget is not None:
            window_focus_name = focused_widget.get_name() or type(focused_widget).__name__

    items = [row["boundText"] for row in realized_rows]
    keys = [row["itemKey"] for row in realized_rows]
    if len(set(keys)) != len(keys):
        raise RuntimeError(f"extracted keys are not unique: {keys!r}")

    return {
        "operation": "Gtk.ListView",
        "values": {
            "items": items,
            "keys": keys,
        },
        "listViewState": {
            "widgetClass": type(list_view).__name__,
            "widgetGType": widget_gtype,
            "isPlainGtkListView": widget_gtype == "GtkListView",
            "cssName": css_name,
            "cssClasses": css_classes,
            "orientation": orient_nick,
            "showSeparators": bool(list_view.get_show_separators()) if hasattr(list_view, "get_show_separators") else None,
            "singleClickActivate": bool(list_view.get_single_click_activate()) if hasattr(list_view, "get_single_click_activate") else None,
            "enableRubberband": bool(list_view.get_enable_rubberband()) if hasattr(list_view, "get_enable_rubberband") else None,
            "modelGType": model_gtype,
            "innerModelGType": inner_model_gtype,
            "modelNItems": model_n_items,
            "factoryGType": factory_gtype,
            "directChildCount": len(all_children),
            "rowCount": len(realized_rows),
            "focusable": bool(list_view.get_focusable()) if hasattr(list_view, "get_focusable") else None,
            "canFocus": bool(list_view.get_can_focus()) if hasattr(list_view, "get_can_focus") else None,
            "hasFocus": bool(list_view.has_focus()) if hasattr(list_view, "has_focus") else False,
            "isFocus": bool(list_view.is_focus()) if hasattr(list_view, "is_focus") else False,
            "stateFlags": state_flags,
            "windowIsActive": window_is_active,
            "initialFocusWidget": initial_focus_widget,
            "windowFocusWidget": window_focus_name,
            "rows": realized_rows,
        },
    }


def realize_into_list_view(list_view, plan, list_view_cls, forbidden_classes, create_model_fn):
    """Populate a fresh native GtkListView strictly from a lowered list-rows plan."""
    _check_plain_list_view(list_view, list_view_cls, forbidden_classes)
    if plan.get("operation") != "list-rows":
        raise ValueError(f"expected list-rows operation, got {plan.get('operation')!r}")

    fields = plan.get("fields") or {}
    items = fields.get("items")
    keys = fields.get("keys")
    if not isinstance(items, list) or not isinstance(keys, list) or len(items) != len(keys):
        raise ValueError("lowered plan must carry matching items and keys lists")
    seen = set()
    for idx, (item, key) in enumerate(zip(items, keys)):
        if not isinstance(item, str) or not item or "\n" in item or "\r" in item:
            raise ValueError(f"lowered plan items[{idx}] must be a non-empty single-line string, got {item!r}")
        if not isinstance(key, str) or not key or "\n" in key or "\r" in key:
            raise ValueError(f"lowered plan keys[{idx}] must be a non-empty single-line string, got {key!r}")
        if key in seen:
            raise ValueError(f"lowered plan duplicate key: {key!r}")
        seen.add(key)

    selection_model, backing_store, created_items = create_model_fn(items, keys)
    list_view.set_model(selection_model)
    return {
        "appliedFields": {
            "items": list(items),
            "keys": list(keys),
        },
        "selectionModel": selection_model,
        "backingStore": backing_store,
        "modelItems": created_items,
    }


def classify_row_reuse(before_rows, after_rows, delta_setup, delta_unbind, delta_bind, swap_indices):
    """Honestly classify how GTK 4 GtkListView handled row widgets across an in-place splice reorder."""
    before_by_widget = {r["rowWidgetId"]: r for r in before_rows}
    before_by_key = {r["itemKey"]: r for r in before_rows}
    rebound_across_keys = []
    same_widget_followed_item = []
    newly_created_on_moved = []
    swap_set = set(swap_indices)

    for row in after_rows:
        wid = row["rowWidgetId"]
        key = row["itemKey"]
        pos = row["position"]
        prev_for_widget = before_by_widget.get(wid)
        if prev_for_widget is not None:
            if prev_for_widget["itemKey"] != key:
                rebound_across_keys.append({
                    "rowWidgetId": wid,
                    "beforeKey": prev_for_widget["itemKey"],
                    "afterKey": key,
                    "beforePosition": prev_for_widget["position"],
                    "afterPosition": pos,
                })
            elif pos in swap_set and prev_for_widget["position"] != pos:
                same_widget_followed_item.append({
                    "rowWidgetId": wid,
                    "itemKey": key,
                    "fromPosition": prev_for_widget["position"],
                    "toPosition": pos,
                })
        elif pos in swap_set:
            prev_for_key = before_by_key.get(key)
            newly_created_on_moved.append({
                "rowWidgetId": wid,
                "itemKey": key,
                "fromPosition": prev_for_key["position"] if prev_for_key else None,
                "toPosition": pos,
            })

    if rebound_across_keys:
        classification = "recycled-row-widgets-across-keys"
    elif len(same_widget_followed_item) == len(swap_indices) and delta_unbind == 0 and delta_bind == 0:
        classification = "moved-bound-row-widgets-by-gobject-identity"
    elif len(same_widget_followed_item) == len(swap_indices):
        classification = "recycled-row-widgets-same-keys"
    elif len(newly_created_on_moved) == len(swap_indices) and delta_setup >= len(swap_indices):
        classification = "recreated-row-widgets-on-splice"
    else:
        classification = "mixed-row-lifecycle"

    return {
        "classification": classification,
        "reboundAcrossKeys": rebound_across_keys,
        "sameWidgetFollowedItem": same_widget_followed_item,
        "newlyCreatedOnMoved": newly_created_on_moved,
    }


def summarize_live_reorder(before_extracted, after_extracted, before_factory, after_factory, swap_indices):
    """Compare pre- and post-splice live GtkListView state, separating row widget reuse from logical keys."""
    idx_a, idx_b = int(swap_indices[0]), int(swap_indices[1])
    before_rows = before_extracted["listViewState"]["rows"]
    after_rows = after_extracted["listViewState"]["rows"]
    n = len(before_rows)
    if len(after_rows) != n:
        raise RuntimeError(f"live reorder changed row count: {n} -> {len(after_rows)}")

    fixed_indices = [i for i in range(n) if i not in (idx_a, idx_b)]
    moved_keys_before = [before_rows[idx_a]["itemKey"], before_rows[idx_b]["itemKey"]]
    fixed_keys = [before_rows[i]["itemKey"] for i in fixed_indices]

    moved_pairs_preserved = (
        after_rows[idx_a]["itemKey"] == before_rows[idx_b]["itemKey"]
        and after_rows[idx_a]["boundText"] == before_rows[idx_b]["boundText"]
        and after_rows[idx_b]["itemKey"] == before_rows[idx_a]["itemKey"]
        and after_rows[idx_b]["boundText"] == before_rows[idx_a]["boundText"]
        and all(
            after_rows[i]["itemKey"] == before_rows[i]["itemKey"]
            and after_rows[i]["boundText"] == before_rows[i]["boundText"]
            for i in fixed_indices
        )
    )
    moved_model_objects_preserved = (
        after_rows[idx_a]["modelObjectId"] is not None
        and after_rows[idx_b]["modelObjectId"] is not None
        and after_rows[idx_a]["modelObjectId"] == before_rows[idx_b]["modelObjectId"]
        and after_rows[idx_b]["modelObjectId"] == before_rows[idx_a]["modelObjectId"]
    )
    fixed_model_objects_preserved = all(
        after_rows[i]["modelObjectId"] == before_rows[i]["modelObjectId"]
        for i in fixed_indices
    )
    fixed_row_widgets_preserved = all(
        after_rows[i]["rowWidgetId"] == before_rows[i]["rowWidgetId"]
        for i in fixed_indices
    )

    delta_setup = after_factory["setupCount"] - before_factory["setupCount"]
    delta_bind = after_factory["bindCount"] - before_factory["bindCount"]
    delta_unbind = after_factory["unbindCount"] - before_factory["unbindCount"]
    delta_teardown = after_factory["teardownCount"] - before_factory["teardownCount"]
    delta_pos = after_factory.get("positionChangedCount", 0) - before_factory.get("positionChangedCount", 0)

    reuse = classify_row_reuse(before_rows, after_rows, delta_setup, delta_unbind, delta_bind, (idx_a, idx_b))
    events_during = after_factory["events"][before_factory["eventCount"]:]

    return {
        "mutationMethod": "Gio.ListStore.splice",
        "swapIndices": [idx_a, idx_b],
        "fixedIndices": fixed_indices,
        "movedKeysBefore": moved_keys_before,
        "fixedKeys": fixed_keys,
        "before": {
            "items": [r["boundText"] for r in before_rows],
            "keys": [r["itemKey"] for r in before_rows],
            "rowWidgetIds": [r["rowWidgetId"] for r in before_rows],
            "listItemIds": [r["listItemId"] for r in before_rows],
            "modelObjectIds": [r["modelObjectId"] for r in before_rows],
            "rowBounds": [r["rowBounds"] for r in before_rows],
            "factoryCounts": {
                "setup": before_factory["setupCount"],
                "bind": before_factory["bindCount"],
                "unbind": before_factory["unbindCount"],
                "teardown": before_factory["teardownCount"],
                "positionChanged": before_factory.get("positionChangedCount", 0),
            },
        },
        "after": {
            "items": [r["boundText"] for r in after_rows],
            "keys": [r["itemKey"] for r in after_rows],
            "rowWidgetIds": [r["rowWidgetId"] for r in after_rows],
            "listItemIds": [r["listItemId"] for r in after_rows],
            "modelObjectIds": [r["modelObjectId"] for r in after_rows],
            "rowBounds": [r["rowBounds"] for r in after_rows],
            "factoryCounts": {
                "setup": after_factory["setupCount"],
                "bind": after_factory["bindCount"],
                "unbind": after_factory["unbindCount"],
                "teardown": after_factory["teardownCount"],
                "positionChanged": after_factory.get("positionChangedCount", 0),
            },
        },
        "factoryDelta": {
            "setup": delta_setup,
            "bind": delta_bind,
            "unbind": delta_unbind,
            "teardown": delta_teardown,
            "positionChanged": delta_pos,
        },
        "movedItemsPreservedKeyPair": moved_pairs_preserved,
        "movedModelObjectsPreservedIdentity": moved_model_objects_preserved,
        "fixedModelObjectsPreservedIdentity": fixed_model_objects_preserved,
        "fixedRowWidgetsPreserved": fixed_row_widgets_preserved,
        "rowReuse": reuse,
        "eventsDuringReorder": events_during,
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


def _wait_for_stable_list_view(
    GLib,
    Gtk,
    window,
    stage,
    list_view,
    tracker,
    width,
    height,
    expected_box,
    expected_row_rects,
    expected_texts=None,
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

    stage_bounds = None
    list_bounds = None
    row_bounds_list = []
    row_texts = []
    row_flags_list = []
    list_flags = []

    while time.monotonic() < deadline:
        while ctx.pending():
            ctx.iteration(False)

        if not recorded_initial_focus and window.get_width() == width and window.get_height() == height:
            focused = window.get_focus()
            initial_focus_widget = (
                (focused.get_name() or type(focused).__name__) if focused is not None else None
            )
            recorded_initial_focus = True

        if window.get_focus() is not None or list_view.has_focus() or list_view.is_focus():
            window.set_focus(None)
            if hasattr(window, "set_focus_visible"):
                window.set_focus_visible(False)
            window.queue_draw()
            last = None
            stable_ticks = 0
            time.sleep(0.025)
            continue

        stage_bounds = _read_bounds(stage, window)
        list_bounds = _read_bounds(list_view, window)
        list_measure = read_widget_measure(list_view, Gtk.Orientation.HORIZONTAL, Gtk.Orientation.VERTICAL)
        list_flags = decode_state_flags(list_view.get_state_flags(), Gtk.StateFlags)

        row_bounds_list = []
        row_texts = []
        row_flags_list = []
        row_widget_ids = []
        rows_clean = True
        for child in _iter_direct_children(list_view):
            if child.get_css_name() != "row":
                continue
            if not (child.get_visible() and child.get_mapped()):
                continue
            rb = _read_bounds(child, window)
            rf = decode_state_flags(child.get_state_flags(), Gtk.StateFlags)
            inner = child.get_first_child()
            if inner is None:
                rows_clean = False
                break
            wid = inner.get_name()
            w_meta = tracker["widgets"].get(wid)
            txt = inner.get_text() if hasattr(inner, "get_text") else None
            if w_meta is None or w_meta["currentKey"] is None or txt != w_meta["currentLabel"]:
                rows_clean = False
                break
            if any(flag in rf for flag in ("selected", "focused", "active", "prelight", "focus-visible")):
                rows_clean = False
                break
            row_bounds_list.append(rb)
            row_texts.append(txt)
            row_flags_list.append(tuple(rf))
            row_widget_ids.append(wid)

        list_clean = not any(flag in list_flags for flag in ("focused", "focus-visible", "active", "selected"))
        texts_ok = expected_texts is None or row_texts == list(expected_texts)
        ready = (
            rows_clean
            and list_clean
            and texts_ok
            and window.get_width() == width
            and window.get_height() == height
            and stage_bounds == [0, 0, width, height]
            and list_bounds == expected_box
            and row_bounds_list == expected_row_rects
            and window.get_focus() is None
            and not list_view.has_focus()
            and not list_view.is_focus()
        )
        if ready:
            snapshot = (
                tuple(stage_bounds),
                tuple(list_bounds),
                tuple(tuple(rb) for rb in row_bounds_list),
                tuple(row_texts),
                tuple(row_widget_ids),
                tuple(row_flags_list),
                list_measure["horizontal"]["min"],
                list_measure["horizontal"]["nat"],
                list_measure["vertical"]["min"],
                list_measure["vertical"]["nat"],
                tracker["bindCount"],
                tracker["unbindCount"],
            )
            if snapshot == last:
                stable_ticks += 1
                if stable_ticks >= 5 and (time.monotonic() - start) >= min_elapsed_s:
                    return stage_bounds, list_bounds, list_measure, initial_focus_widget
            else:
                last = snapshot
                stable_ticks = 0
        time.sleep(0.025)

    raise RuntimeError(
        "GtkListView layout failed to stabilize before timeout "
        f"(stage={stage_bounds}, list={list_bounds}, expected_box={expected_box}, "
        f"rows={row_bounds_list}, expected_rows={expected_row_rects}, "
        f"texts={row_texts}, expected_texts={expected_texts}, "
        f"list_flags={list_flags}, row_flags={row_flags_list}, "
        f"tracker=setup:{tracker['setupCount']}/bind:{tracker['bindCount']}/unbind:{tracker['unbindCount']})"
    )


def _new_stage_box(Gtk):
    stage = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    stage.set_name("stage")
    stage.set_halign(Gtk.Align.FILL)
    stage.set_valign(Gtk.Align.FILL)
    stage.set_hexpand(True)
    stage.set_vexpand(True)
    return stage


def _new_independent_list_view(Gtk, mode, pres):
    widget = Gtk.ListView()
    widget.set_name(f"realized-{mode}")
    widget.set_orientation(Gtk.Orientation.VERTICAL)
    widget.set_single_click_activate(False)
    widget.set_show_separators(False)
    widget.set_enable_rubberband(False)
    widget.set_size_request(int(pres["box"]["width"]), int(pres["box"]["height"]))
    widget.set_halign(Gtk.Align.START)
    widget.set_valign(Gtk.Align.START)
    widget.set_hexpand(False)
    widget.set_vexpand(False)
    widget.set_focusable(False)
    widget.set_can_focus(False)
    return widget


def _make_row_label_builder(Gtk, Pango, row_height):
    def _make_label(widget_id):
        label = Gtk.Label()
        label.set_name(widget_id)
        label.set_xalign(0.0)
        label.set_yalign(0.5)
        label.set_halign(Gtk.Align.FILL)
        label.set_valign(Gtk.Align.FILL)
        label.set_hexpand(True)
        label.set_vexpand(False)
        label.set_single_line_mode(True)
        label.set_wrap(False)
        label.set_ellipsize(Pango.EllipsizeMode.NONE)
        label.set_selectable(False)
        label.set_focusable(False)
        label.set_can_focus(False)
        label.set_size_request(-1, int(row_height))
        return label

    return _make_label


_LIST_ITEM_CLASS = None


def _get_list_item_class(GObject):
    global _LIST_ITEM_CLASS
    if _LIST_ITEM_CLASS is not None:
        return _LIST_ITEM_CLASS

    class DuiListItem(GObject.Object):
        __gtype_name__ = "DuiListItem"
        item_key = GObject.Property(type=str, default="")
        item_label = GObject.Property(type=str, default="")
        instance_id = GObject.Property(type=str, default="")

        def __init__(self, item_key, item_label, instance_id):
            super().__init__(
                item_key=str(item_key),
                item_label=str(item_label),
                instance_id=str(instance_id),
            )

    _LIST_ITEM_CLASS = DuiListItem
    return DuiListItem


def _expected_row_rects(pres, count):
    pad = _clean_float(pres["stagePadding"])
    bw = _clean_float(pres["borderWidth"])
    row_w = _clean_float(pres["box"]["width"] - 2 * pres["borderWidth"])
    row_h = _clean_float(pres["rowHeight"])
    return [
        [_clean_float(pad + bw), _clean_float(pad + bw + i * row_h), row_w, row_h]
        for i in range(count)
    ]


def run_capture(phase, out_dir, authored_path=None):
    if phase not in ("extract", "realize"):
        raise ValueError(f"phase must be 'extract' or 'realize', got {phase!r}")
    sys.path.insert(0, str(HERE.parent / "gtk-grid-native"))
    from probe import gtk_version, import_gtk, snapshot_window

    Gdk, GLib, Gtk = import_gtk()
    import gi

    gi.require_version("Pango", "1.0")
    from gi.repository import GdkX11, Gio, GObject, Pango

    Gtk.init()
    version = gtk_version(Gtk)["version"]
    assert version == PINNED_GTK_VERSION, f"expected GTK {PINNED_GTK_VERSION}, got {version}"

    forbidden_classes = tuple(
        cls
        for cls in (
            getattr(Gtk, "ListBox", None),
            getattr(Gtk, "ColumnView", None),
            getattr(Gtk, "GridView", None),
            getattr(Gtk, "FlowBox", None),
            getattr(Gtk, "Box", None),
        )
        if cls is not None
    )

    authored = load_authored(authored_path)
    pres = authored["presentation"]
    separator = authored["recordSeparator"]
    pad = _clean_float(pres["stagePadding"])
    box_w = _clean_float(pres["box"]["width"])
    box_h = _clean_float(pres["box"]["height"])
    expected_box = [pad, pad, box_w, box_h]
    swap_indices = tuple(int(i) for i in authored["controls"]["reorderSwapIndices"])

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

    list_item_cls = _get_list_item_class(GObject)
    make_label_fn = _make_row_label_builder(Gtk, Pango, pres["rowHeight"])

    def create_realized_model(items, keys):
        store = Gio.ListStore.new(list_item_cls)
        created = []
        for idx, (text, key) in enumerate(zip(items, keys)):
            obj = list_item_cls(key, text, f"model-item-{idx + 1}")
            store.append(obj)
            created.append(obj)
        selection = Gtk.NoSelection.new(store)
        return selection, store, created

    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    scale = int(os.environ["GDK_SCALE"])
    linked = linked_runtime()
    modes = EXTRACT_MODES if phase == "extract" else REALIZE_MODES

    for width, height in VIEWPORTS:
        case = out / f"{width}-{scale}"
        case.mkdir(parents=True, exist_ok=True)
        phase_row_logs = {}

        for mode in modes:
            tracker, handlers, snapshot_factory = create_factory_tracker(make_label_fn, separator=separator)
            backing_store = None
            expected_after_reorder = None

            if phase == "extract":
                builder = Gtk.Builder.new_from_file(str(HERE / "source.ui"))
                list_view = builder.get_object(authored["primaryWidgetId"])
                factory = builder.get_object(authored["sourceFactoryId"])
                assert list_view is not None, f"missing authored widget {authored['primaryWidgetId']}"
                assert factory is not None, f"missing authored factory {authored['sourceFactoryId']}"
                _check_plain_list_view(list_view, Gtk.ListView, forbidden_classes)
                for sig, fn in handlers.items():
                    factory.connect(sig, fn)
                list_view.set_factory(factory)
                expected_count = int(list_view.get_model().get_n_items())
                expected_texts = None
            else:
                lowered = json.loads((case / "lowered.json").read_text(encoding="utf-8"))
                plan = lowered[PLAN_KEY_BY_MODE[mode]]
                list_view = _new_independent_list_view(Gtk, mode, pres)
                factory = Gtk.SignalListItemFactory()
                for sig, fn in handlers.items():
                    factory.connect(sig, fn)
                list_view.set_factory(factory)
                applied = realize_into_list_view(
                    list_view,
                    plan,
                    Gtk.ListView,
                    forbidden_classes,
                    create_realized_model,
                )
                backing_store = applied["backingStore"]
                expected_count = len(plan["fields"]["items"])
                expected_texts = list(plan["fields"]["items"])
                if mode == "live-reordered":
                    expected_after_reorder = lowered["reordered"]["fields"]

            stage = _new_stage_box(Gtk)
            stage.append(list_view)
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

            stage_bounds, list_bounds, list_measure, loop_initial_focus = _wait_for_stable_list_view(
                GLib,
                Gtk,
                window,
                stage,
                list_view,
                tracker,
                width,
                height,
                expected_box=expected_box,
                expected_row_rects=_expected_row_rects(pres, expected_count),
                expected_texts=expected_texts,
                min_elapsed_s=0.14,
            )
            initial_focus_widget = initial_present_focus_name or loop_initial_focus
            assert window.get_scale_factor() == scale

            live_reorder_probe = None
            if mode == "live-reordered":
                before_extracted = extract_from_list_view(
                    list_view,
                    Gtk.ListView,
                    forbidden_classes,
                    Gtk.StateFlags,
                    tracker,
                    window=window,
                    separator=separator,
                    initial_focus_widget=initial_focus_widget,
                )
                before_factory = snapshot_factory()
                idx_a, idx_b = swap_indices
                assert idx_b == idx_a + 1, "live splice swap expects adjacent indices"
                obj_a = backing_store.get_item(idx_a)
                obj_b = backing_store.get_item(idx_b)
                backing_store.splice(idx_a, 2, [obj_b, obj_a])
                assert backing_store.get_item(idx_a) is obj_b
                assert backing_store.get_item(idx_b) is obj_a

                stage_bounds, list_bounds, list_measure, _ = _wait_for_stable_list_view(
                    GLib,
                    Gtk,
                    window,
                    stage,
                    list_view,
                    tracker,
                    width,
                    height,
                    expected_box=expected_box,
                    expected_row_rects=_expected_row_rects(pres, len(expected_after_reorder["items"])),
                    expected_texts=expected_after_reorder["items"],
                    min_elapsed_s=0.14,
                )
                extracted = extract_from_list_view(
                    list_view,
                    Gtk.ListView,
                    forbidden_classes,
                    Gtk.StateFlags,
                    tracker,
                    window=window,
                    separator=separator,
                    initial_focus_widget=initial_focus_widget,
                )
                assert extracted["values"] == expected_after_reorder, (
                    f"live-reordered extracted {extracted['values']!r} != expected {expected_after_reorder!r}"
                )
                after_factory = snapshot_factory()
                live_reorder_probe = summarize_live_reorder(
                    before_extracted,
                    extracted,
                    before_factory,
                    after_factory,
                    swap_indices,
                )
            else:
                extracted = extract_from_list_view(
                    list_view,
                    Gtk.ListView,
                    forbidden_classes,
                    Gtk.StateFlags,
                    tracker,
                    window=window,
                    separator=separator,
                    initial_focus_widget=initial_focus_widget,
                )

            if phase == "extract":
                (case / "read.json").write_text(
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

            factory_snapshot = snapshot_factory()

            # Post-capture probe on live-reordered: splice in fresh GObject instances carrying
            # the swapped logical keys to directly observe GTK row-widget recycling vs GObject* move.
            row_reuse_probe = None
            if mode == "live-reordered":
                idx_a, idx_b = swap_indices
                fresh_a = list_item_cls(
                    extracted["values"]["keys"][idx_b],
                    extracted["values"]["items"][idx_b],
                    "model-item-fresh-a",
                )
                fresh_b = list_item_cls(
                    extracted["values"]["keys"][idx_a],
                    extracted["values"]["items"][idx_a],
                    "model-item-fresh-b",
                )
                backing_store.splice(idx_a, 2, [fresh_a, fresh_b])
                expected_post_fresh = list(extracted["values"]["items"])
                expected_post_fresh[idx_a], expected_post_fresh[idx_b] = (
                    expected_post_fresh[idx_b],
                    expected_post_fresh[idx_a],
                )
                _wait_for_stable_list_view(
                    GLib,
                    Gtk,
                    window,
                    stage,
                    list_view,
                    tracker,
                    width,
                    height,
                    expected_box=expected_box,
                    expected_row_rects=_expected_row_rects(pres, len(expected_post_fresh)),
                    expected_texts=expected_post_fresh,
                    min_elapsed_s=0.08,
                )
                after_fresh_extracted = extract_from_list_view(
                    list_view,
                    Gtk.ListView,
                    forbidden_classes,
                    Gtk.StateFlags,
                    tracker,
                    window=window,
                    separator=separator,
                    initial_focus_widget=initial_focus_widget,
                )
                after_fresh_factory = snapshot_factory()
                row_reuse_probe = summarize_live_reorder(
                    extracted,
                    after_fresh_extracted,
                    factory_snapshot,
                    after_fresh_factory,
                    swap_indices,
                )
                row_reuse_probe["capturedBeforeProbe"] = True
                row_reuse_probe["probeKind"] = "fresh-gobject-splice-swap"

            phase_row_logs[mode] = {
                "extractedValues": extracted["values"],
                "modelGType": extracted["listViewState"]["modelGType"],
                "innerModelGType": extracted["listViewState"]["innerModelGType"],
                "factoryGType": extracted["listViewState"]["factoryGType"],
                "rowCount": extracted["listViewState"]["rowCount"],
                "rows": [
                    {
                        "position": r["position"],
                        "siblingIndex": r["siblingIndex"],
                        "rowWidgetId": r["rowWidgetId"],
                        "listItemId": r["listItemId"],
                        "modelObjectId": r["modelObjectId"],
                        "itemKey": r["itemKey"],
                        "keySource": r["keySource"],
                        "boundText": r["boundText"],
                        "rowBounds": r["rowBounds"],
                        "childBounds": r["childBounds"],
                    }
                    for r in extracted["listViewState"]["rows"]
                ],
                "factoryCounts": {
                    "setup": factory_snapshot["setupCount"],
                    "bind": factory_snapshot["bindCount"],
                    "unbind": factory_snapshot["unbindCount"],
                    "teardown": factory_snapshot["teardownCount"],
                    "positionChanged": factory_snapshot["positionChangedCount"],
                },
                "liveReorderProbe": live_reorder_probe,
                "rowReuseProbe": row_reuse_probe,
            }

            record = {
                "gtk": version,
                "backend": os.environ.get("GDK_BACKEND"),
                "mode": mode,
                "viewport": [width, height],
                "scale": scale,
                "extractedValues": extracted["values"],
                "listViewState": extracted["listViewState"],
                "stageBounds": stage_bounds,
                "listViewBounds": list_bounds,
                "listViewMeasure": list_measure,
                "factoryLifecycle": factory_snapshot,
                "liveReorderProbe": live_reorder_probe,
                "rowReuseProbe": row_reuse_probe,
                "linked": linked,
                "capture": snap,
                "x11": {"xid": hex(xid), "xwdSha256": hashlib.sha256(xwd).hexdigest()},
            }
            (case / f"{mode}.json").write_text(
                json.dumps(record, indent=2, ensure_ascii=False) + "\n",
                encoding="utf-8",
            )
            window.destroy()

        if phase == "extract":
            (case / "row-log-extract.json").write_text(
                json.dumps(
                    {
                        "gtk": version,
                        "viewport": [width, height],
                        "scale": scale,
                        "modes": phase_row_logs,
                    },
                    indent=2,
                    ensure_ascii=False,
                )
                + "\n",
                encoding="utf-8",
            )
        else:
            extract_log_path = case / "row-log-extract.json"
            extract_modes = {}
            if extract_log_path.is_file():
                extract_modes = json.loads(extract_log_path.read_text(encoding="utf-8")).get("modes") or {}
            combined = {}
            for m in ALL_MODES:
                if m in extract_modes:
                    combined[m] = extract_modes[m]
                elif m in phase_row_logs:
                    combined[m] = phase_row_logs[m]
            (case / "row-log.json").write_text(
                json.dumps(
                    {
                        "gtk": version,
                        "backend": os.environ.get("GDK_BACKEND"),
                        "viewport": [width, height],
                        "scale": scale,
                        "modes": combined,
                    },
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
