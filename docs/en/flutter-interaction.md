English | [简体中文](../zh-CN/flutter-interaction.md) | [한국어](../ko/flutter-interaction.md)

# Flutter mobile interaction trace

Start with a single occurrence and the [interaction scenarios](flutter-interaction-scenarios.md). [Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L407) and [dui](https://github.com/de-novo/dui/tree/a8d8d3b942299f1dc2c3e4c32a5be94457b159b5) are the source baselines. These findings concern source reachability. No app, gesture, key, native input or accessibility test was run.

- **Pointer.** [Native samples and event conversion](flutter-pointers.md) → [callbacks and recognizers](flutter-detectors.md) → [hit path and winner](flutter-recognition.md) → [drag, drop and reorder](flutter-drag.md).
- **Keys.** [Physical identity](flutter-physical-keys.md) and [logical identity](flutter-logical-keys.md) → [event and pressed state](flutter-key-events.md) → [focus and traversal](flutter-focus.md) → [shortcut and intent](flutter-shortcuts.md) → [editing](flutter-editing.md).
- **Assistive actions.** Compare [semantic inputs](flutter-semantics.md), [modality changes](flutter-input.md) and [embedded platform surfaces](flutter-platform-views.md). Read the resulting focus, model and paint independently.

## Inventory and model

The [inventory](platform-inventory.md) records `not-visual` for the following 13 `gestures` paths and 5 `dart:ui` pointer paths. The label concerns direct style conversion. Recheck the event, coordinate and derived-state roles below.

| Origin | Paths |
| --- | --- |
| `dart:ui.PointerData` | `orientation`, `rotation`, `scale`, `size` |
| `dart:ui.PointerDataPacket` | `data` |
| `gestures.HitTestEntry` | `transform` |
| `gestures.LeastSquaresSolver` | `x`, `y` |
| `gestures.PointerEvent` | `orientation`, `position`, `size`, `transform` |
| `gestures.PointerPanZoomUpdateEvent` | `rotation`, `scale` |
| `gestures.PointerScaleEvent` | `scale` |
| `gestures.ScaleUpdateDetails` | `rotation`, `scale` |
| `gestures.VelocityEstimate` | `offset` |

- Keep hit transforms and logical coordinates with the exact layout frame. Track pressure, velocity, scale and rotation as event data, algorithm inputs or readback. A user's callback can turn them into a new transform, position or state. Capture the applied result with its owner and source. An unanswered transition stays unknown.
- `widgets.Dismissible.background` also has `not-visual`. Yet [directional background choice](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L613) and [reveal](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L656) affect visible children. Classify this as a conditional slot. Probe `widgets.GestureDetector.behavior` as targeting and `widgets.FocusNode.offset` as geometry readback. Only a known style winner missing from the model belongs in `unmodeledStyle`.
- [Official host](flutter-host.md) checks can supply deterministic events, pump time and inspect callback, focus, element, overlay, layout and semantics. Match an original on the same build and device configuration separately. Compare the [versioned model, shared layout and GPUI](flutter-model.md) without re-evaluating callbacks in a renderer. Use `unverified` for missing comparison and `unrenderable` with a reason for drawing failures.

## Reproduction sources

Parsed the following 61 selected official source files without syntax diagnostics using Dart analyzer 14.8.0. Count unqualified calls to the 3 named test functions at their syntax locations. Links point to the first site. Among 1418 sites, 216 have `variant` and 32 have `skip` arguments. Loops, helpers, skip conditions and variants can change execution totals. These counts do not show test outcomes.

| File | `test` | `testGesture` | `testWidgets` |
| --- | --- | --- | --- |
| [`cupertino/button_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/button_test.dart#L18) | 0 | 0 | 35 |
| [`gestures/arena_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/arena_test.dart#L66) | 10 | 0 | 0 |
| [`gestures/debug_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/debug_test.dart#L10) | 2 | 0 | 3 |
| [`gestures/double_tap_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/double_tap_test.dart#L97) | 0 | 23 | 0 |
| [`gestures/drag_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/drag_test.dart#L14) | 0 | 43 | 0 |
| [`gestures/events_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/events_test.dart#L14) | 20 | 4 | 0 |
| [`gestures/force_press_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/force_press_test.dart#L14) | 0 | 9 | 0 |
| [`gestures/gesture_binding_resample_event_on_widget_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/gesture_binding_resample_event_on_widget_test.dart#L13) | 0 | 0 | 2 |
| [`gestures/gesture_binding_resample_event_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/gesture_binding_resample_event_test.dart#L55) | 1 | 0 | 0 |
| [`gestures/gesture_binding_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/gesture_binding_test.dart#L105) | 20 | 0 | 0 |
| [`gestures/gesture_config_regression_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/gesture_config_regression_test.dart#L86) | 0 | 0 | 2 |
| [`gestures/hit_test_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/hit_test_test.dart#L9) | 3 | 0 | 0 |
| [`gestures/locking_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/locking_test.dart#L42) | 1 | 0 | 0 |
| [`gestures/long_press_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/long_press_test.dart#L61) | 0 | 26 | 0 |
| [`gestures/lsq_solver_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/lsq_solver_test.dart#L14) | 5 | 0 | 0 |
| [`gestures/monodrag_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/monodrag_test.dart#L16) | 1 | 5 | 1 |
| [`gestures/multidrag_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/multidrag_test.dart#L16) | 2 | 3 | 0 |
| [`gestures/multitap_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/multitap_test.dart#L13) | 0 | 2 | 0 |
| [`gestures/pointer_router_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/pointer_router_test.dart#L12) | 9 | 0 | 0 |
| [`gestures/pointer_signal_resolver_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/pointer_signal_resolver_test.dart#L40) | 5 | 0 | 0 |
| [`gestures/recognizer_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/recognizer_test.dart#L30) | 3 | 4 | 0 |
| [`gestures/resampler_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/resampler_test.dart#L65) | 10 | 0 | 0 |
| [`gestures/scale_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/scale_test.dart#L15) | 0 | 15 | 0 |
| [`gestures/serial_tap_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/serial_tap_test.dart#L73) | 0 | 16 | 0 |
| [`gestures/tap_and_drag_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/tap_and_drag_test.dart#L129) | 0 | 31 | 0 |
| [`gestures/tap_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/tap_test.dart#L64) | 0 | 33 | 0 |
| [`gestures/team_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/team_test.dart#L13) | 4 | 2 | 0 |
| [`gestures/transformed_double_tap_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/transformed_double_tap_test.dart#L12) | 0 | 0 | 2 |
| [`gestures/transformed_long_press_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/transformed_long_press_test.dart#L12) | 0 | 0 | 3 |
| [`gestures/transformed_monodrag_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/transformed_monodrag_test.dart#L15) | 0 | 0 | 8 |
| [`gestures/transformed_scale_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/transformed_scale_test.dart#L9) | 0 | 0 | 1 |
| [`gestures/transformed_tap_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/transformed_tap_test.dart#L12) | 0 | 0 | 3 |
| [`gestures/velocity_tracker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/velocity_tracker_test.dart#L38) | 0 | 0 | 11 |
| [`material/ink_well_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/ink_well_test.dart#L22) | 0 | 0 | 55 |
| [`material/reorderable_list_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/reorderable_list_test.dart#L70) | 0 | 0 | 70 |
| [`rendering/mouse_tracker_cursor_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/rendering/mouse_tracker_cursor_test.dart#L71) | 9 | 0 | 0 |
| [`rendering/mouse_tracker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/rendering/mouse_tracker_test.dart#L77) | 12 | 0 | 0 |
| [`services/hardware_keyboard_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/hardware_keyboard_test.dart#L18) | 0 | 0 | 12 |
| [`services/keyboard_key_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/keyboard_key_test.dart#L10) | 11 | 0 | 0 |
| [`services/keyboard_maps_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/keyboard_maps_test.dart#L9) | 1 | 0 | 0 |
| [`services/raw_keyboard_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/raw_keyboard_test.dart#L20) | 77 | 0 | 30 |
| [`widgets/absorb_pointer_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/absorb_pointer_test.dart#L11) | 0 | 0 | 3 |
| [`widgets/actions_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/actions_test.dart#L16) | 0 | 0 | 47 |
| [`widgets/default_text_editing_shortcuts_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/default_text_editing_shortcuts_test.dart#L60) | 0 | 0 | 22 |
| [`widgets/dismissible_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L263) | 0 | 0 | 36 |
| [`widgets/drag_boundary_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/drag_boundary_test.dart#L9) | 0 | 0 | 3 |
| [`widgets/draggable_scrollable_sheet_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_scrollable_sheet_test.dart#L77) | 0 | 0 | 51 |
| [`widgets/draggable_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L15) | 0 | 0 | 73 |
| [`widgets/editable_text_shortcuts_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_shortcuts_test.dart#L124) | 0 | 0 | 121 |
| [`widgets/focus_manager_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/focus_manager_test.dart#L23) | 3 | 0 | 51 |
| [`widgets/focus_scope_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/focus_scope_test.dart#L16) | 0 | 0 | 46 |
| [`widgets/focus_traversal_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/focus_traversal_test.dart#L20) | 0 | 0 | 64 |
| [`widgets/gesture_detector_semantics_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/gesture_detector_semantics_test.dart#L13) | 0 | 0 | 21 |
| [`widgets/gesture_detector_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/gesture_detector_test.dart#L13) | 2 | 0 | 27 |
| [`widgets/hit_testing_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/hit_testing_test.dart#L11) | 0 | 0 | 3 |
| [`widgets/keyboard_listener_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/keyboard_listener_test.dart#L10) | 0 | 0 | 4 |
| [`widgets/listener_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/listener_test.dart#L15) | 0 | 0 | 8 |
| [`widgets/mouse_region_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/mouse_region_test.dart#L70) | 0 | 0 | 43 |
| [`widgets/reorderable_list_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/reorderable_list_test.dart#L19) | 0 | 0 | 49 |
| [`widgets/shortcuts_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/shortcuts_test.dart#L19) | 17 | 0 | 45 |
| [`widgets/tap_region_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/tap_region_test.dart#L39) | 0 | 0 | 19 |
| 61 | 228 | 216 | 974 |
