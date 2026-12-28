[English](../en/flutter-interaction.md) | 简体中文 | [한국어](../ko/flutter-interaction.md)

# Flutter 移动交互跟踪

从单一出现位置与[交互场景](flutter-interaction-scenarios.md)开始。基准为 [Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L407) 和 [dui](https://github.com/de-novo/dui/tree/a8d8d3b942299f1dc2c3e4c32a5be94457b159b5) 源码。结论限于源代码路径。未运行应用、手势、按键、原生输入或无障碍测试。

- **指针。**[原生样本与事件转换](flutter-pointers.md) → [回调与识别器](flutter-detectors.md) → [命中路径与胜者](flutter-recognition.md) → [拖放与排序](flutter-drag.md)。
- **按键。**[物理标识](flutter-physical-keys.md)与[逻辑标识](flutter-logical-keys.md) → [事件与按下状态](flutter-key-events.md) → [焦点与遍历](flutter-focus.md) → [快捷键与意图](flutter-shortcuts.md) → [编辑](flutter-editing.md)。
- **辅助操作。**对照[语义输入](flutter-semantics.md)、[输入方式变化](flutter-input.md)与[嵌入平台表面](flutter-platform-views.md)。独立读取结果焦点、模型和绘制。

## 清单与模型

[清单](platform-inventory.md)为以下 13 个 `gestures` 路径和 5 个 `dart:ui` 指针路径记录 `not-visual`。该标签针对直接样式转换。下表复查事件、坐标及派生状态的作用。

| 来源 | 路径 |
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

- 保存命中变换与逻辑坐标及对应布局帧。将压力、速度、缩放及旋转作为事件数据、算法输入或读回值跟踪。用户回调可将其变为新变换、位置或状态。记录生效结果、所有者和来源。未确定的转换保持未知。
- `widgets.Dismissible.background` 也标为 `not-visual`。[方向背景选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L613)及[显露](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L656)影响可见子项。将其归入条件插槽。按命中目标检查 `widgets.GestureDetector.behavior`，按几何读回检查 `widgets.FocusNode.offset`。只有已确认生效而模型缺失的样式才归入 `unmodeledStyle`。
- [官方宿主](flutter-host.md)检查可供给确定事件并推进时间，核查回调、焦点、元素、浮层、布局及语义。另与同构建和设备配置的原始结果对照。对照[版本模型、共享布局和 GPUI](flutter-model.md)，渲染器不重新计算回调。缺对照用 `unverified`，绘制失败用 `unrenderable` 并注明原因。

## 复现来源

用 Dart 分析器 14.8.0 解析下列 61 个选定的官方源文件，无语法诊断。按语法位置统计无目标表达式的 3 个指定测试函数调用。链接指向首个位置。1418 处中有 216 处带 `variant`、32 处带 `skip` 参数。循环、辅助方法、跳过条件和变体会改变执行总数。这些数字不代表测试结果。

| 文件 | `test` | `testGesture` | `testWidgets` |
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
