from pathlib import Path
import unittest

import capture

HERE = Path(__file__).resolve().parent


class FakeStateFlags:
    ACTIVE = 1 << 0
    PRELIGHT = 1 << 1
    SELECTED = 1 << 2
    INSENSITIVE = 1 << 3
    INCONSISTENT = 1 << 4
    FOCUSED = 1 << 5
    BACKDROP = 1 << 6
    DIR_LTR = 1 << 7
    DIR_RTL = 1 << 8
    LINK = 1 << 9
    VISITED = 1 << 10
    CHECKED = 1 << 11
    DROP_ACTIVE = 1 << 12
    FOCUS_VISIBLE = 1 << 13
    FOCUS_WITHIN = 1 << 14


class FakeRect:
    def __init__(self, x, y, w, h):
        self.x = x
        self.y = y
        self.width = w
        self.height = h

    def get_x(self):
        return self.x

    def get_y(self):
        return self.y

    def get_width(self):
        return self.width

    def get_height(self):
        return self.height


class FakeLayout:
    def __init__(self, text):
        self._text = text

    def get_pixel_extents(self):
        w = len(self._text) * 9
        return FakeRect(0, 2, w, 14), FakeRect(0, 0, w, 19)


class FakeGType:
    def __init__(self, name):
        self.name = name


class FakeLabel:
    __gtype__ = FakeGType("GtkLabel")

    def __init__(self, text=""):
        self._text = text

    def get_text(self):
        return self._text

    def get_css_name(self):
        return "label"

    def get_layout(self):
        return FakeLayout(self._text)

    def get_layout_offsets(self):
        return (0, 0)

    def compute_bounds(self, _window):
        w = len(self._text) * 9
        return True, FakeRect(16 + (240 - w) / 2, 28, w, 19)


class FakeButton:
    __gtype__ = FakeGType("GtkButton")

    def __init__(self, label="", sensitive=True, action_name=None, activate_behavior=None):
        self._label = label
        self._child = FakeLabel(label)
        self._sensitive = sensitive
        self._action_name = action_name
        self._focusable = True
        self._can_focus = True
        self._has_focus = False
        self._is_focus = False
        self._has_frame = True
        self._use_underline = False
        self._can_shrink = False
        self._css_classes = ["text-button"]
        self._active_flag = False
        self._activate_behavior = activate_behavior

    def get_name(self):
        return "fake-button"

    def get_label(self):
        return self._label

    def set_label(self, label):
        self._label = label
        self._child = FakeLabel(label)

    def get_child(self):
        return self._child

    def get_sensitive(self):
        return self._sensitive

    def is_sensitive(self):
        return self._sensitive

    def set_sensitive(self, value):
        self._sensitive = bool(value)

    def get_action_name(self):
        return self._action_name

    def set_action_name(self, action_name):
        self._action_name = action_name

    def get_action_target_value(self):
        return None

    def get_has_frame(self):
        return self._has_frame

    def get_use_underline(self):
        return self._use_underline

    def get_can_shrink(self):
        return self._can_shrink

    def get_focusable(self):
        return self._focusable

    def get_can_focus(self):
        return self._can_focus

    def has_focus(self):
        return self._has_focus

    def is_focus(self):
        return self._is_focus

    def get_state_flags(self):
        flags = FakeStateFlags.DIR_LTR
        if not self._sensitive:
            flags |= FakeStateFlags.INSENSITIVE
        if self._has_focus:
            flags |= FakeStateFlags.FOCUSED
        if self._active_flag:
            flags |= FakeStateFlags.ACTIVE
        return flags

    def get_css_name(self):
        return "button"

    def get_css_classes(self):
        return list(self._css_classes)

    def activate(self):
        if self._activate_behavior is not None:
            return self._activate_behavior(self)
        return True


class FakeToggleButton(FakeButton):
    __gtype__ = FakeGType("GtkToggleButton")


class FakeWindow:
    def __init__(self, focus=None, active=False):
        self._focus = focus
        self._active = active

    def get_focus(self):
        return self._focus

    def is_active(self):
        return self._active


class CaptureHelperTests(unittest.TestCase):
    def test_authored_and_source_ui_align_and_use_standalone_gtk_button(self):
        authored = capture.load_authored()
        objects = capture.parse_source_ui()
        self.assertIn("button-primary", objects)
        self.assertEqual(objects["button-primary"]["class"], "GtkButton")
        props = objects["button-primary"]["properties"]
        self.assertEqual(props["label"], authored["primary"]["label"])
        self.assertEqual(props["sensitive"], "true")
        self.assertEqual(props["action-name"], authored["primary"]["action"])
        self.assertEqual(props["width-request"], str(authored["presentation"]["box"]["width"]))
        self.assertEqual(props["height-request"], str(authored["presentation"]["box"]["height"]))
        css = capture.build_css(authored)
        self.assertIn("#stage { padding: 16px; }", css)
        self.assertIn("button > label {", css)
        self.assertIn("button:disabled {", css)
        self.assertIn("button:disabled > label {", css)
        self.assertIn("button.keyboard-activating", css)

    def test_extract_reads_live_gtk_button_and_rejects_toggle_button(self):
        widget = FakeButton(label="Save", sensitive=True, action_name="probe.counter-primary")
        action_info = {
            "prefix": "probe",
            "actions": {
                "probe.counter-primary": {"shortName": "counter-primary", "enabled": True},
                "probe.counter-alt": {"shortName": "counter-alt", "enabled": True},
            },
        }
        out = capture.extract_from_button_widget(
            widget,
            FakeButton,
            (FakeToggleButton,),
            FakeStateFlags,
            window=FakeWindow(focus=None, active=False),
            action_registry_info=action_info,
        )
        self.assertEqual(out["operation"], "Gtk.Button")
        self.assertEqual(
            out["values"],
            {"label": "Save", "enabled": True, "action": "probe.counter-primary"},
        )
        bs = out["buttonState"]
        self.assertEqual(bs["widgetGType"], "GtkButton")
        self.assertEqual(bs["isPlainGtkButton"], True)
        self.assertEqual(bs["cssName"], "button")
        self.assertEqual(bs["childWidgetGType"], "GtkLabel")
        self.assertEqual(bs["childText"], "Save")
        self.assertEqual(bs["action"], "probe.counter-primary")
        self.assertEqual(bs["actionRegisteredInGroup"], True)
        self.assertEqual(bs["actionEnabledInGroup"], True)
        self.assertEqual(bs["hasInsensitiveFlag"], False)
        self.assertEqual(bs["hasFocus"], False)

        with self.assertRaises(TypeError):
            capture.extract_from_button_widget(
                FakeToggleButton(label="Save"),
                FakeButton,
                (FakeToggleButton,),
                FakeStateFlags,
            )

    def test_realize_applies_fields_and_validates_inputs(self):
        plan = {
            "operation": "button",
            "fields": {"label": "Save", "enabled": True, "action": "probe.counter-alt"},
            "platformFields": {},
        }
        btn = FakeButton()
        applied = capture.realize_into_button_widget(btn, plan, FakeButton, (FakeToggleButton,))
        self.assertEqual(btn.get_label(), "Save")
        self.assertEqual(btn.get_sensitive(), True)
        self.assertEqual(btn.get_action_name(), "probe.counter-alt")
        self.assertEqual(applied["appliedPlatformFields"], {"actionEnabled": True})

        unbound_plan = {
            "operation": "button",
            "fields": {"label": "Save", "enabled": True, "action": ""},
            "platformFields": {},
        }
        btn_unbound = FakeButton(action_name="probe.counter-primary")
        capture.realize_into_button_widget(btn_unbound, unbound_plan, FakeButton, (FakeToggleButton,))
        self.assertIsNone(btn_unbound.get_action_name())

        disabled_action_plan = {
            "operation": "button",
            "fields": {"label": "Save", "enabled": False, "action": "probe.counter-primary"},
            "platformFields": {"actionEnabled": False},
        }
        btn_dis = FakeButton()
        applied_dis = capture.realize_into_button_widget(btn_dis, disabled_action_plan, FakeButton, (FakeToggleButton,))
        self.assertEqual(btn_dis.get_sensitive(), False)
        self.assertEqual(applied_dis["appliedPlatformFields"], {"actionEnabled": False})

        with self.assertRaises(ValueError):
            capture.realize_into_button_widget(
                FakeButton(),
                {"operation": "button", "fields": {"label": "a\nb", "enabled": True, "action": ""}},
                FakeButton,
                (FakeToggleButton,),
            )
        with self.assertRaises(ValueError):
            capture.realize_into_button_widget(
                FakeButton(),
                {"operation": "button", "fields": {"label": "Save", "enabled": True, "action": "nodot"}},
                FakeButton,
                (FakeToggleButton,),
            )
        with self.assertRaises(TypeError):
            capture.realize_into_button_widget(FakeToggleButton(), plan, FakeButton, (FakeToggleButton,))

    def test_probe_button_activation_records_delayed_250ms_dispatch_and_distinguishes_disabled_outcomes(self):
        now = [0.0]

        def fake_clock():
            return now[0]

        def fake_sleep(dt):
            now[0] += dt

        action_info = {
            "prefix": "probe",
            "actions": {
                "probe.counter-primary": {"shortName": "counter-primary", "enabled": True},
                "probe.counter-alt": {"shortName": "counter-alt", "enabled": True},
            },
        }
        tracker = {
            "t0": None,
            "seq": 0,
            "activateSignalCount": 0,
            "clickedSignalCount": 0,
            "actionHandlerCounts": {"probe.counter-primary": 0, "probe.counter-alt": 0},
            "dispatchedActions": [],
            "events": [],
        }
        fired_timeout = [False]

        def on_activate(btn):
            tracker["activateSignalCount"] += 1
            btn._css_classes.append("keyboard-activating")
            tracker["events"].append({
                "seq": 1,
                "kind": "widget-signal",
                "name": "Gtk.Button::activate",
                "elapsedMs": 0.5,
                "stateFlags": ["dir-ltr"],
                "cssClasses": sorted(btn._css_classes),
            })
            return True

        btn = FakeButton(label="Save", sensitive=True, action_name="probe.counter-alt", activate_behavior=on_activate)

        def pump():
            if not fired_timeout[0] and now[0] >= 0.25:
                fired_timeout[0] = True
                btn._css_classes.remove("keyboard-activating")
                tracker["clickedSignalCount"] += 1
                tracker["events"].append({
                    "seq": 2,
                    "kind": "widget-signal",
                    "name": "Gtk.Button::clicked",
                    "elapsedMs": 250.0,
                    "stateFlags": ["dir-ltr"],
                    "cssClasses": sorted(btn._css_classes),
                })
                tracker["actionHandlerCounts"]["probe.counter-alt"] += 1
                tracker["dispatchedActions"].append({"actionName": "probe.counter-alt", "elapsedMs": 250.2})
                tracker["events"].append({
                    "seq": 3,
                    "kind": "action-handler",
                    "name": "probe.counter-alt",
                    "elapsedMs": 250.2,
                    "stateFlags": ["dir-ltr"],
                    "cssClasses": sorted(btn._css_classes),
                })

        result = capture.probe_button_activation(
            button=btn,
            tracker=tracker,
            state_flags_enum=FakeStateFlags,
            pump_iteration=pump,
            action_registry_info=action_info,
            clock=fake_clock,
            sleeper=fake_sleep,
        )
        self.assertEqual(result["triggerMethod"], "Gtk.Widget.activate")
        self.assertEqual(result["syntheticClickedEmitted"], False)
        self.assertEqual(result["preActivation"]["totalActionDispatches"], 0)
        self.assertEqual(result["postActivation"]["activateSignalCount"], 1)
        self.assertEqual(result["postActivation"]["clickedSignalCount"], 1)
        self.assertEqual(result["postActivation"]["actionHandlerCounts"], {
            "probe.counter-primary": 0,
            "probe.counter-alt": 1,
        })
        self.assertEqual(result["observedKeyboardActivatingClass"], True)
        self.assertEqual(result["timing"]["completedWithinWaitBudget"], True)
        self.assertEqual(result["outcome"], "dispatched-bound-action")

        # Verify honest disabled outcome classifier across all distinct GTK behaviors
        self.assertEqual(
            capture.classify_activation_outcome(False, "probe.counter-primary", False, True, 1, 1, []),
            "disabled-clicked-emitted-action-blocked",
        )
        self.assertEqual(
            capture.classify_activation_outcome(
                False,
                "probe.counter-primary",
                True,
                True,
                1,
                1,
                [{"actionName": "probe.counter-primary", "elapsedMs": 250.0}],
            ),
            "disabled-programmatic-activate-dispatched-enabled-action",
        )
        self.assertEqual(
            capture.classify_activation_outcome(False, "probe.counter-primary", True, False, 0, 0, []),
            "disabled-blocked-before-activate",
        )


if __name__ == "__main__":
    unittest.main()
