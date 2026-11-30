#!/usr/bin/env python3
"""Capture authored standalone GtkButton or independently realize lowered control.action plans.

Opt-in GTK 4.24.1 experiment. Uses standalone Gtk.Button (never Gtk.ToggleButton,
Gtk.LinkButton, Gtk.CheckButton, Gtk.MenuButton, or a drawn substitution), reads live
label/sensitivity/action-name/focus/child-label state and allocation, captures stable
raw mapped-window X11 XWD + GSK Cairo PNG before activation, and then measures
supported programmatic GTK activation (Gtk.Widget.activate) against local harmless
named Gio.SimpleAction counters. Pure helpers are importable without GTK.
"""

from datetime import datetime, timezone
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
    "label-changed",
    "action-rebound",
    "unbound",
    "disabled",
    "disabled-action",
    "blank",
    "disabled-blank",
)
ALL_MODES = EXTRACT_MODES + REALIZE_MODES

PLAN_KEY_BY_MODE = {
    "target": "target",
    "repeat": "repeat",
    "label-changed": "labelChanged",
    "action-rebound": "actionRebound",
    "unbound": "unbound",
    "disabled": "disabled",
    "disabled-action": "disabledAction",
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


def _round_ms(value):
    return round(float(value), 3)


def load_authored(path=None):
    target = Path(path) if path is not None else HERE / "authored.json"
    data = json.loads(target.read_text(encoding="utf-8"))
    if data.get("meaning") != "control.action":
        raise ValueError(f"invalid authored meaning: {data.get('meaning')!r}")
    if data.get("sourceOperation") != "Gtk.Button":
        raise ValueError(f"invalid sourceOperation: {data.get('sourceOperation')!r}")
    if data.get("targetOperation") != "button":
        raise ValueError(f"invalid targetOperation: {data.get('targetOperation')!r}")
    box = (data.get("presentation") or {}).get("box") or {}
    if int(box.get("width", 0)) <= 0 or int(box.get("height", 0)) <= 0:
        raise ValueError("presentation.box width/height must be positive")
    primary = data.get("primary") or {}
    if not isinstance(primary.get("label"), str) or not primary["label"]:
        raise ValueError("authored.primary.label must be a non-empty string")
    if not isinstance(primary.get("enabled"), bool):
        raise ValueError("authored.primary.enabled must be a bool")
    if not isinstance(primary.get("action"), str) or "." not in primary["action"]:
        raise ValueError("authored.primary.action must be a namespaced action name")
    actions = data.get("actions") or {}
    if not actions.get("primary") or not actions.get("alternate"):
        raise ValueError("authored.actions must define primary and alternate action names")
    if actions["primary"] == actions["alternate"]:
        raise ValueError("authored.actions primary and alternate must differ")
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
    sentinel = pres["activeSentinelColor"]
    return " ".join([
        "window, box {"
        f" background-color: {bg};"
        " padding: 0; margin: 0; border: none; border-radius: 0;"
        " box-shadow: none; outline: none; min-width: 0; min-height: 0;"
        " transition: none; animation: none; }",
        f"#stage {{ padding: {pad}px; }}",
        "button {"
        f" background-color: {pres['enabledFill']};"
        " background-image: none;"
        f" color: {pres['enabledTextColor']};"
        f' font-family: "{family}"; font-size: {size_px}px;'
        " font-weight: 400; font-style: normal;"
        " text-shadow: none; -gtk-icon-shadow: none;"
        f" padding: {pv}px {ph}px; margin: 0;"
        f" border: {bw}px solid {pres['enabledBorder']}; border-radius: 0;"
        " box-shadow: none; outline: none; outline-width: 0; outline-offset: 0;"
        " min-width: 0; min-height: 0;"
        " opacity: 1; filter: none; transition: none; animation: none; }",
        "button > label {"
        " color: inherit; background-color: transparent; background-image: none;"
        " padding: 0; margin: 0; border: none; box-shadow: none; text-shadow: none;"
        " outline: none; min-width: 0; min-height: 0; opacity: 1; filter: none; }",
        "button:disabled {"
        f" background-color: {pres['disabledFill']};"
        " background-image: none;"
        f" color: {pres['disabledTextColor']};"
        f" border: {bw}px solid {pres['disabledBorder']};"
        " box-shadow: none; text-shadow: none; outline: none;"
        " opacity: 1; filter: none; }",
        "button:disabled > label {"
        f" color: {pres['disabledTextColor']};"
        " opacity: 1; filter: none; }",
        "button:active, button.keyboard-activating, button:focus, button:focus-visible {"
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


def _check_plain_button(widget, button_cls, forbidden_subclasses):
    if not isinstance(widget, button_cls):
        raise TypeError(f"expected standalone Gtk.Button, got {type(widget).__name__}")
    for forbidden in forbidden_subclasses or ():
        if forbidden is not None and isinstance(widget, forbidden):
            raise TypeError(f"subclass {type(widget).__name__} is forbidden; must use standalone Gtk.Button")


def extract_from_button_widget(
    widget,
    button_cls,
    forbidden_subclasses,
    state_flags_enum,
    window=None,
    action_registry_info=None,
    initial_focus_widget=None,
):
    """Extract label, enabled, action, and full standalone GtkButton widget state."""
    _check_plain_button(widget, button_cls, forbidden_subclasses)

    label_raw = widget.get_label()
    label = "" if label_raw is None else str(label_raw)
    if "\n" in label or "\r" in label:
        raise RuntimeError(f"GtkButton label must be single-line: {label!r}")

    sensitive = bool(widget.get_sensitive())
    is_sensitive = bool(widget.is_sensitive())

    action_raw = widget.get_action_name()
    action = "" if action_raw is None else str(action_raw)
    target_val = widget.get_action_target_value() if hasattr(widget, "get_action_target_value") else None
    target_repr = target_val.print_(True) if (target_val is not None and hasattr(target_val, "print_")) else (
        None if target_val is None else str(target_val)
    )

    state_flags = decode_state_flags(widget.get_state_flags(), state_flags_enum)
    has_insensitive_flag = "insensitive" in state_flags
    has_focused_flag = "focused" in state_flags
    has_active_flag = "active" in state_flags

    has_focus = bool(widget.has_focus())
    is_focus = bool(widget.is_focus())
    focusable = bool(widget.get_focusable())
    can_focus = bool(widget.get_can_focus())

    window_focus_name = None
    window_is_active = None
    if window is not None:
        window_is_active = bool(window.is_active()) if hasattr(window, "is_active") else None
        focused_widget = window.get_focus() if hasattr(window, "get_focus") else None
        if focused_widget is not None:
            window_focus_name = focused_widget.get_name() or type(focused_widget).__name__

    child = widget.get_child() if hasattr(widget, "get_child") else None
    child_gtype = None
    child_css_name = None
    child_text = None
    child_bounds = None
    child_layout = None
    if child is not None:
        cg = getattr(child, "__gtype__", None)
        child_gtype = getattr(cg, "name", type(child).__name__)
        child_css_name = child.get_css_name() if hasattr(child, "get_css_name") else None
        child_text = child.get_text() if hasattr(child, "get_text") else None
        child_bounds = _read_bounds(child, window)
        child_layout = read_child_label_layout(child)
        if child_text is not None and child_text != label:
            raise RuntimeError(f"GtkButton child label {child_text!r} != get_label() {label!r}")

    gtype = getattr(widget, "__gtype__", None)
    widget_gtype = getattr(gtype, "name", type(widget).__name__)
    css_name = widget.get_css_name() if hasattr(widget, "get_css_name") else None
    css_classes = sorted(list(widget.get_css_classes())) if hasattr(widget, "get_css_classes") else []

    reg = action_registry_info or {}
    registered_actions = reg.get("actions") or {}
    action_registered = bool(action and action in registered_actions)
    action_enabled_in_group = registered_actions[action]["enabled"] if action_registered else None

    values = {
        "label": label,
        "enabled": sensitive,
        "action": action,
    }
    return {
        "operation": "Gtk.Button",
        "values": values,
        "buttonState": {
            "widgetClass": type(widget).__name__,
            "widgetGType": widget_gtype,
            "isPlainGtkButton": widget_gtype == "GtkButton",
            "cssName": css_name,
            "cssClasses": css_classes,
            "childWidgetGType": child_gtype,
            "childCssName": child_css_name,
            "childText": child_text,
            "childBounds": child_bounds,
            "childLayout": child_layout,
            "labelRaw": label_raw,
            "label": label,
            "labelLength": len(label),
            "hasFrame": bool(widget.get_has_frame()) if hasattr(widget, "get_has_frame") else None,
            "useUnderline": bool(widget.get_use_underline()) if hasattr(widget, "get_use_underline") else None,
            "canShrink": bool(widget.get_can_shrink()) if hasattr(widget, "get_can_shrink") else None,
            "sensitive": sensitive,
            "isSensitive": is_sensitive,
            "focusable": focusable,
            "canFocus": can_focus,
            "hasFocus": has_focus,
            "isFocus": is_focus,
            "stateFlags": state_flags,
            "hasInsensitiveFlag": has_insensitive_flag,
            "hasFocusedFlag": has_focused_flag,
            "hasActiveFlag": has_active_flag,
            "windowIsActive": window_is_active,
            "initialFocusWidget": initial_focus_widget,
            "windowFocusWidget": window_focus_name,
            "actionNameRaw": action_raw,
            "action": action,
            "actionTargetValue": target_repr,
            "actionGroupPrefix": reg.get("prefix"),
            "actionRegisteredInGroup": action_registered,
            "actionEnabledInGroup": action_enabled_in_group,
        },
    }


def realize_into_button_widget(widget, plan, button_cls, forbidden_subclasses):
    """Configure a fresh standalone GtkButton solely from a lowered button plan."""
    _check_plain_button(widget, button_cls, forbidden_subclasses)
    if plan.get("operation") != "button":
        raise ValueError(f"expected button operation, got {plan.get('operation')!r}")

    fields = plan.get("fields") or {}
    label = fields.get("label")
    enabled = fields.get("enabled")
    action = fields.get("action")
    if not isinstance(label, str) or "\n" in label or "\r" in label:
        raise ValueError(f"lowered plan label must be a single-line string, got {label!r}")
    if not isinstance(enabled, bool):
        raise ValueError(f"lowered plan enabled must be a bool, got {enabled!r}")
    if not isinstance(action, str) or "\n" in action or "\r" in action:
        raise ValueError(f"lowered plan action must be a single-line string, got {action!r}")
    if action and "." not in action:
        raise ValueError(f"lowered plan action must be empty or <group>.<name>, got {action!r}")

    platform_fields = plan.get("platformFields") or {}
    action_enabled = platform_fields.get("actionEnabled", True)
    if not isinstance(action_enabled, bool):
        raise ValueError(f"lowered plan platformFields.actionEnabled must be bool, got {action_enabled!r}")

    widget.set_label(label)
    widget.set_action_name(action if action else None)
    widget.set_sensitive(enabled)

    return {
        "appliedFields": {
            "label": label,
            "enabled": enabled,
            "action": action,
        },
        "appliedPlatformFields": {
            "actionEnabled": action_enabled,
        },
    }


def classify_activation_outcome(
    pre_sensitive,
    bound_action,
    action_enabled,
    activate_return,
    activate_signal_count,
    clicked_signal_count,
    dispatched_actions,
):
    """Honestly classify observed programmatic Gtk.Widget.activate outcome."""
    dispatched_count = len(dispatched_actions)
    if pre_sensitive:
        if not bound_action:
            if activate_return and activate_signal_count == 1 and clicked_signal_count == 1 and dispatched_count == 0:
                return "clicked-without-action-binding"
            return "unexpected-unbound-outcome"
        if (
            activate_return
            and activate_signal_count == 1
            and clicked_signal_count == 1
            and dispatched_count == 1
            and dispatched_actions[0]["actionName"] == bound_action
        ):
            return "dispatched-bound-action"
        return "unexpected-enabled-outcome"

    # Disabled widget (sensitive=False either via widget set_sensitive or via GSimpleAction.set_enabled)
    if dispatched_count == 0 and clicked_signal_count == 0 and activate_signal_count == 0:
        return "disabled-blocked-before-activate"
    if dispatched_count == 0 and clicked_signal_count == 0 and activate_signal_count > 0:
        return "disabled-activate-emitted-no-clicked-no-action"
    if dispatched_count == 0 and clicked_signal_count > 0:
        return "disabled-clicked-emitted-action-blocked"
    if dispatched_count > 0:
        if action_enabled is True:
            return "disabled-programmatic-activate-dispatched-enabled-action"
        return "disabled-unexpected-action-dispatch"
    return "disabled-unclassified"


def probe_button_activation(
    button,
    tracker,
    state_flags_enum,
    pump_iteration,
    action_registry_info,
    expected_timeout_ms=250,
    min_wait_ms=420,
    wait_budget_ms=700,
    post_settle_ms=100,
    clock=time.monotonic,
    sleeper=time.sleep,
):
    """Trigger supported programmatic GTK activation (Gtk.Widget.activate) and wait for completion.

    Explicitly separates pre-trigger binding from post-trigger observed dispatch,
    records actual signal and handler counts, timing, CSS/state-flag transitions,
    and disabled outcomes honestly without substituting synthetic clicked emissions
    or claiming real user pointer/keyboard delivery.
    """
    bound_before = button.get_action_name()
    reg_actions = (action_registry_info or {}).get("actions") or {}
    action_registered = bool(bound_before and bound_before in reg_actions)
    action_enabled = reg_actions[bound_before]["enabled"] if action_registered else None
    pre_sensitive = bool(button.get_sensitive())
    pre_is_sensitive = bool(button.is_sensitive())
    pre_flags = decode_state_flags(button.get_state_flags(), state_flags_enum)
    pre_classes = sorted(list(button.get_css_classes())) if hasattr(button, "get_css_classes") else []

    pre_snapshot = {
        "boundActionName": bound_before,
        "actionRegisteredInGroup": action_registered,
        "actionEnabledInGroup": action_enabled,
        "sensitive": pre_sensitive,
        "isSensitive": pre_is_sensitive,
        "stateFlags": pre_flags,
        "cssClasses": pre_classes,
        "activateSignalCount": tracker["activateSignalCount"],
        "clickedSignalCount": tracker["clickedSignalCount"],
        "actionHandlerCounts": dict(tracker["actionHandlerCounts"]),
        "totalActionDispatches": len(tracker["dispatchedActions"]),
    }

    trigger_wall_utc = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ")
    t0 = clock()
    tracker["t0"] = t0

    activate_return = bool(button.activate())
    activate_return_ms = _round_ms((clock() - t0) * 1000.0)

    kb_obs_ms = None
    kb_clear_ms = None
    active_obs_ms = None
    active_clear_ms = None
    prev_kb = False
    prev_active = False

    while True:
        pump_iteration()
        now_ms = (clock() - t0) * 1000.0
        cur_flags = decode_state_flags(button.get_state_flags(), state_flags_enum)
        cur_classes = sorted(list(button.get_css_classes())) if hasattr(button, "get_css_classes") else []
        cur_kb = "keyboard-activating" in cur_classes
        cur_active = "active" in cur_flags

        if cur_kb and kb_obs_ms is None:
            kb_obs_ms = _round_ms(now_ms)
        if prev_kb and not cur_kb and kb_clear_ms is None:
            kb_clear_ms = _round_ms(now_ms)
        if cur_active and active_obs_ms is None:
            active_obs_ms = _round_ms(now_ms)
        if prev_active and not cur_active and active_clear_ms is None:
            active_clear_ms = _round_ms(now_ms)
        prev_kb = cur_kb
        prev_active = cur_active

        last_event_ms = tracker["events"][-1]["elapsedMs"] if tracker["events"] else None
        if now_ms >= wait_budget_ms:
            break
        if (
            now_ms >= min_wait_ms
            and not cur_kb
            and not cur_active
            and (last_event_ms is None or (now_ms - last_event_ms) >= post_settle_ms)
        ):
            break
        sleeper(0.005)

    wait_elapsed_ms = _round_ms((clock() - t0) * 1000.0)
    post_flags = decode_state_flags(button.get_state_flags(), state_flags_enum)
    post_classes = sorted(list(button.get_css_classes())) if hasattr(button, "get_css_classes") else []
    completed_within_budget = (
        "keyboard-activating" not in post_classes
        and "active" not in post_flags
        and wait_elapsed_ms < wait_budget_ms
    )

    activate_ms = [e["elapsedMs"] for e in tracker["events"] if e["name"] == "Gtk.Button::activate"]
    clicked_ms = [e["elapsedMs"] for e in tracker["events"] if e["name"] == "Gtk.Button::clicked"]
    dispatch_ms = [d["elapsedMs"] for d in tracker["dispatchedActions"]]

    outcome = classify_activation_outcome(
        pre_sensitive=pre_sensitive,
        bound_action=bound_before,
        action_enabled=action_enabled,
        activate_return=activate_return,
        activate_signal_count=tracker["activateSignalCount"],
        clicked_signal_count=tracker["clickedSignalCount"],
        dispatched_actions=tracker["dispatchedActions"],
    )

    return {
        "capturedBeforeActivation": True,
        "triggerMethod": "Gtk.Widget.activate",
        "syntheticClickedEmitted": False,
        "userPointerDelivered": False,
        "userKeyboardDelivered": False,
        "preActivation": pre_snapshot,
        "triggerWallUtc": trigger_wall_utc,
        "activateReturn": activate_return,
        "activateReturnMs": activate_return_ms,
        "timing": {
            "expectedGtkTimeoutMs": int(expected_timeout_ms),
            "minWaitMs": int(min_wait_ms),
            "waitBudgetMs": int(wait_budget_ms),
            "postSettleMs": int(post_settle_ms),
            "waitElapsedMs": wait_elapsed_ms,
            "activateSignalMs": activate_ms,
            "clickedSignalMs": clicked_ms,
            "actionDispatchMs": dispatch_ms,
            "keyboardActivatingObservedMs": kb_obs_ms,
            "keyboardActivatingClearedMs": kb_clear_ms,
            "activeStateFlagObservedMs": active_obs_ms,
            "activeStateFlagClearedMs": active_clear_ms,
            "completedWithinWaitBudget": completed_within_budget,
        },
        "observedKeyboardActivatingClass": kb_obs_ms is not None,
        "observedActiveStateFlag": active_obs_ms is not None,
        "postActivation": {
            "boundActionName": button.get_action_name(),
            "sensitive": bool(button.get_sensitive()),
            "isSensitive": bool(button.is_sensitive()),
            "stateFlags": post_flags,
            "cssClasses": post_classes,
            "activateSignalCount": tracker["activateSignalCount"],
            "clickedSignalCount": tracker["clickedSignalCount"],
            "actionHandlerCounts": dict(tracker["actionHandlerCounts"]),
            "totalActionDispatches": len(tracker["dispatchedActions"]),
            "dispatchedActions": list(tracker["dispatchedActions"]),
        },
        "events": list(tracker["events"]),
        "outcome": outcome,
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


def _wait_for_stable_button_widget(
    GLib,
    Gtk,
    window,
    stage,
    button,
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

        # Ensure deterministic unfocused, unactivated steady-state capture across all modes.
        if window.get_focus() is not None or button.has_focus() or button.is_focus():
            window.set_focus(None)
            if hasattr(window, "set_focus_visible"):
                window.set_focus_visible(False)
            window.queue_draw()
            last = None
            stable_ticks = 0
            time.sleep(0.025)
            continue

        stage_bounds = _read_bounds(stage, window)
        button_bounds = _read_bounds(button, window)
        button_measure = read_widget_measure(button, Gtk.Orientation.HORIZONTAL, Gtk.Orientation.VERTICAL)
        flags = decode_state_flags(button.get_state_flags(), Gtk.StateFlags)
        classes = sorted(list(button.get_css_classes()))
        has_insensitive = "insensitive" in flags
        has_focused = "focused" in flags
        has_active = "active" in flags or "keyboard-activating" in classes

        ready = (
            window.get_width() == width
            and window.get_height() == height
            and stage_bounds == [0, 0, width, height]
            and button_bounds == expected_box
            and window.get_focus() is None
            and not button.has_focus()
            and not button.is_focus()
            and not has_focused
            and not has_active
            and bool(button.get_sensitive()) == expected_sensitive
            and bool(button.is_sensitive()) == expected_sensitive
            and has_insensitive == (not expected_sensitive)
        )
        if ready:
            snapshot = (
                tuple(stage_bounds),
                tuple(button_bounds),
                button_measure["horizontal"]["min"],
                button_measure["horizontal"]["nat"],
                button_measure["vertical"]["min"],
                button_measure["vertical"]["nat"],
                tuple(flags),
                tuple(classes),
            )
            if snapshot == last:
                stable_ticks += 1
                if stable_ticks >= 5 and (time.monotonic() - start) >= min_elapsed_s:
                    return stage_bounds, button_bounds, button_measure, initial_focus_widget
            else:
                last = snapshot
                stable_ticks = 0
        time.sleep(0.025)
    raise RuntimeError(
        f"GtkButton layout failed to stabilize before timeout "
        f"(last={last}, stage={stage_bounds}, button={button_bounds}, "
        f"expected_sensitive={expected_sensitive}, sensitive={button.get_sensitive()}/{button.is_sensitive()}, "
        f"flags={flags}, classes={classes}, focus={window.get_focus()})"
    )


def _new_stage_box(Gtk):
    stage = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    stage.set_name("stage")
    stage.set_halign(Gtk.Align.FILL)
    stage.set_valign(Gtk.Align.FILL)
    stage.set_hexpand(True)
    stage.set_vexpand(True)
    return stage


def _new_independent_button_widget(Gtk, name, pres):
    widget = Gtk.Button()
    widget.set_name(f"realized-{name}")
    widget.set_has_frame(True)
    widget.set_use_underline(False)
    if hasattr(widget, "set_can_shrink"):
        widget.set_can_shrink(False)
    widget.set_size_request(int(pres["box"]["width"]), int(pres["box"]["height"]))
    widget.set_halign(Gtk.Align.START)
    widget.set_valign(Gtk.Align.START)
    widget.set_hexpand(False)
    widget.set_vexpand(False)
    widget.set_focusable(True)
    widget.set_can_focus(True)
    return widget


def _setup_action_group_and_tracker(Gio, Gtk, authored, button, disable_primary_action=False):
    prefix = authored["actionGroupPrefix"]
    primary_full = authored["actions"]["primary"]
    alt_full = authored["actions"]["alternate"]
    all_full = (primary_full, alt_full)

    tracker = {
        "t0": None,
        "seq": 0,
        "activateSignalCount": 0,
        "clickedSignalCount": 0,
        "actionHandlerCounts": {name: 0 for name in all_full},
        "dispatchedActions": [],
        "events": [],
    }

    def record_event(kind, name):
        tracker["seq"] += 1
        elapsed_ms = _round_ms((time.monotonic() - tracker["t0"]) * 1000.0) if tracker["t0"] is not None else None
        tracker["events"].append({
            "seq": tracker["seq"],
            "kind": kind,
            "name": name,
            "elapsedMs": elapsed_ms,
            "stateFlags": decode_state_flags(button.get_state_flags(), Gtk.StateFlags),
            "cssClasses": sorted(list(button.get_css_classes())),
        })
        return elapsed_ms

    group = Gio.SimpleActionGroup()
    action_info = {"prefix": prefix, "actions": {}}

    for full_name in all_full:
        action_prefix, short_name = full_name.split(".", 1)
        if action_prefix != prefix:
            raise ValueError(f"action {full_name!r} does not match prefix {prefix!r}")
        action = Gio.SimpleAction.new(short_name, None)
        if disable_primary_action and full_name == primary_full:
            action.set_enabled(False)

        def _make_handler(bound_full):
            def _on_action_activate(_act, _param):
                tracker["actionHandlerCounts"][bound_full] += 1
                elapsed_ms = record_event("action-handler", bound_full)
                tracker["dispatchedActions"].append({
                    "actionName": bound_full,
                    "elapsedMs": elapsed_ms,
                })

            return _on_action_activate

        action.connect("activate", _make_handler(full_name))
        group.add_action(action)
        action_info["actions"][full_name] = {
            "shortName": short_name,
            "enabled": bool(action.get_enabled()),
        }

    def _on_button_activate(_btn):
        tracker["activateSignalCount"] += 1
        record_event("widget-signal", "Gtk.Button::activate")

    def _on_button_clicked(_btn):
        tracker["clickedSignalCount"] += 1
        record_event("widget-signal", "Gtk.Button::clicked")

    button.connect("activate", _on_button_activate)
    button.connect("clicked", _on_button_clicked)

    return group, tracker, action_info


def run_capture(phase, out_dir, authored_path=None):
    if phase not in ("extract", "realize"):
        raise ValueError(f"phase must be 'extract' or 'realize', got {phase!r}")
    sys.path.insert(0, str(HERE.parent / "gtk-grid-native"))
    from probe import gtk_version, import_gtk, snapshot_window

    Gdk, GLib, Gtk = import_gtk()
    from gi.repository import GdkX11, Gio

    Gtk.init()
    version = gtk_version(Gtk)["version"]
    assert version == PINNED_GTK_VERSION, f"expected GTK {PINNED_GTK_VERSION}, got {version}"

    forbidden_subclasses = tuple(
        cls
        for cls in (
            getattr(Gtk, "ToggleButton", None),
            getattr(Gtk, "LinkButton", None),
            getattr(Gtk, "LockButton", None),
            getattr(Gtk, "CheckButton", None),
            getattr(Gtk, "MenuButton", None),
        )
        if cls is not None
    )

    authored = load_authored(authored_path)
    pres = authored["presentation"]
    act_cfg = authored["activation"]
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

    ctx = GLib.MainContext.default()

    def pump_iteration():
        while ctx.pending():
            ctx.iteration(False)

    for width, height in VIEWPORTS:
        case = out / f"{width}-{scale}"
        case.mkdir(parents=True, exist_ok=True)
        phase_action_rows = {}

        for mode in modes:
            disable_primary_action = False
            post_root_force_insensitive = False

            if phase == "extract":
                widget_id = authored["primaryWidgetId"]
                builder = Gtk.Builder.new_from_file(str(HERE / "source.ui"))
                button = builder.get_object(widget_id)
                assert button is not None, f"missing authored widget {widget_id}"
                _check_plain_button(button, Gtk.Button, forbidden_subclasses)
                expected_sensitive = None
            else:
                lowered = json.loads((case / "lowered.json").read_text(encoding="utf-8"))
                plan = lowered[PLAN_KEY_BY_MODE[mode]]
                button = _new_independent_button_widget(Gtk, mode, pres)
                applied = realize_into_button_widget(button, plan, Gtk.Button, forbidden_subclasses)
                expected_sensitive = bool(plan["fields"]["enabled"])
                disable_primary_action = not bool(applied["appliedPlatformFields"]["actionEnabled"])
                post_root_force_insensitive = (not expected_sensitive) and (not disable_primary_action)

            group, tracker, action_info = _setup_action_group_and_tracker(
                Gio,
                Gtk,
                authored,
                button,
                disable_primary_action=disable_primary_action,
            )

            stage = _new_stage_box(Gtk)
            stage.append(button)
            window = Gtk.Window(decorated=False, resizable=False)
            window.set_default_size(width, height)
            window.insert_action_group(authored["actionGroupPrefix"], group)
            window.set_child(stage)

            if phase == "extract":
                # Read live sensitivity after rooting into window with the action group attached,
                # since GtkActionHelper temporarily marks unrooted actionable widgets insensitive.
                expected_sensitive = bool(button.get_sensitive())
            elif post_root_force_insensitive:
                # GtkActionHelper syncs sensitivity from the enabled GAction on rooting;
                # explicitly disable widget sensitivity after rooting to isolate widget-level disabled state.
                button.set_sensitive(False)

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

            stage_bounds, button_bounds, button_measure, loop_initial_focus = _wait_for_stable_button_widget(
                GLib,
                Gtk,
                window,
                stage,
                button,
                width,
                height,
                expected_box=expected_box,
                expected_sensitive=expected_sensitive,
                min_elapsed_s=0.14,
            )
            initial_focus_widget = initial_present_focus_name or loop_initial_focus

            assert window.get_scale_factor() == scale

            extracted = extract_from_button_widget(
                button,
                Gtk.Button,
                forbidden_subclasses,
                Gtk.StateFlags,
                window=window,
                action_registry_info=action_info,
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

            # Visual captures are taken BEFORE triggering activation so steady-state frames
            # never mix in transient keyboard-activating / active animation styling.
            window.get_display().sync()
            xid = GdkX11.X11Surface.get_xid(window.get_surface())
            xwd = subprocess.check_output(["xwd", "-silent", "-nobdrs", "-screen", "-id", hex(xid)])
            (case / f"{mode}.xwd.gz").write_bytes(gzip.compress(xwd, mtime=0))
            snap = snapshot_window(window, str(case / f"{mode}.png"))
            assert [snap["width"], snap["height"]] == [width * scale, height * scale]

            activation_probe = probe_button_activation(
                button=button,
                tracker=tracker,
                state_flags_enum=Gtk.StateFlags,
                pump_iteration=pump_iteration,
                action_registry_info=action_info,
                expected_timeout_ms=act_cfg["expectedGtkTimeoutMs"],
                min_wait_ms=act_cfg["minWaitMs"],
                wait_budget_ms=act_cfg["waitBudgetMs"],
                post_settle_ms=act_cfg["postSettleMs"],
            )

            phase_action_rows[mode] = activation_probe

            record = {
                "gtk": version,
                "backend": os.environ.get("GDK_BACKEND"),
                "mode": mode,
                "viewport": [width, height],
                "scale": scale,
                "extractedValues": extracted["values"],
                "buttonState": extracted["buttonState"],
                "stageBounds": stage_bounds,
                "buttonBounds": button_bounds,
                "buttonMeasure": button_measure,
                "activationProbe": activation_probe,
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
            (case / "action-log-extract.json").write_text(
                json.dumps(
                    {
                        "gtk": version,
                        "viewport": [width, height],
                        "scale": scale,
                        "modes": phase_action_rows,
                    },
                    indent=2,
                    ensure_ascii=False,
                )
                + "\n",
                encoding="utf-8",
            )
        else:
            extract_log_path = case / "action-log-extract.json"
            extract_modes = {}
            if extract_log_path.is_file():
                extract_modes = json.loads(extract_log_path.read_text(encoding="utf-8")).get("modes") or {}
            combined = {}
            for m in ALL_MODES:
                if m in extract_modes:
                    combined[m] = extract_modes[m]
                elif m in phase_action_rows:
                    combined[m] = phase_action_rows[m]
            (case / "action-log.json").write_text(
                json.dumps(
                    {
                        "gtk": version,
                        "backend": os.environ.get("GDK_BACKEND"),
                        "viewport": [width, height],
                        "scale": scale,
                        "actionGroupPrefix": authored["actionGroupPrefix"],
                        "registeredActions": [authored["actions"]["primary"], authored["actions"]["alternate"]],
                        "triggerMethod": act_cfg["triggerMethod"],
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
