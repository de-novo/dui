[English](../en/flutter-interaction.md) | [简体中文](../zh-CN/flutter-interaction.md) | 한국어

# Flutter 모바일 상호작용 추적

특정 등장 위치 하나와 [상호작용 시나리오](flutter-interaction-scenarios.md)에서 시작한다. [Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L407)와 [dui](https://github.com/de-novo/dui/tree/a8d8d3b942299f1dc2c3e4c32a5be94457b159b5) 소스가 기준이다. 여기서 확인한 것은 소스 경로다. 앱이나 제스처·키·네이티브 입력·접근성 테스트를 실행하지 않았다.

- **포인터.** [원본 표본과 이벤트 변환](flutter-pointers.md) → [콜백과 인식기](flutter-detectors.md) → [적중 경로와 승자](flutter-recognition.md) → [드래그·드롭·순서 변경](flutter-drag.md).
- **키.** [물리 식별자](flutter-physical-keys.md)와 [논리 식별자](flutter-logical-keys.md) → [이벤트와 눌림 상태](flutter-key-events.md) → [포커스와 순회](flutter-focus.md) → [단축키와 인텐트](flutter-shortcuts.md) → [편집](flutter-editing.md).
- **접근성 동작.** [의미 입력](flutter-semantics.md), [입력 방식 변경](flutter-input.md), [내장 플랫폼 화면](flutter-platform-views.md)을 대조한다. 결과 포커스, 모델과 그리기는 독립적으로 읽는다.

## 인벤토리와 모델

[인벤토리](platform-inventory.md)는 아래 `gestures` 경로 13개와 `dart:ui` 포인터 경로 5개에 `not-visual`을 기록한다. 이는 직접 스타일 변환에 관한 표시다. 이벤트, 좌표와 파생 상태의 역할을 다음처럼 재검토한다.

| 출처 | 경로 |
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

- 적중 변환과 논리 좌표를 정확한 레이아웃 프레임과 보존한다. 압력, 속도, 배율과 회전은 이벤트 데이터, 계산 입력이나 판독으로 추적한다. 사용자 콜백이 이를 새 변환, 위치나 상태로 바꿀 수 있다. 적용 결과를 소유자와 출처와 함께 남긴다. 답이 없는 전이는 미확인이다.
- `widgets.Dismissible.background`도 `not-visual`이다. [방향별 배경 선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L613)과 [노출](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L656)은 보이는 자식에 영향을 준다. 조건부 슬롯으로 분류한다. `widgets.GestureDetector.behavior`는 대상 결정으로, `widgets.FocusNode.offset`은 기하 판독으로 점검한다. 확인된 최종 스타일이 모델에서 빠진 경우만 `unmodeledStyle`에 둔다.
- [공식 호스트](flutter-host.md) 검사에서 결정적 이벤트와 시간 진행을 제공하고 콜백, 포커스, 요소, 오버레이, 레이아웃, 의미를 확인할 수 있다. 같은 빌드와 기기 설정의 원본을 따로 대조한다. 렌더러가 콜백을 재평가하지 않도록 [버전 모델, 공통 레이아웃과 GPUI](flutter-model.md)를 비교한다. 대조가 없으면 `unverified`, 그리기에 실패하면 사유와 `unrenderable`을 쓴다.

## 재현 출처

Dart 분석기 14.8.0으로 선정한 공식 소스 파일 61개를 구문 진단 없이 파싱했다. 이름을 지정한 테스트 함수 3개의 대상 표현식 없는 호출을 구문 위치별로 센다. 링크는 첫 위치다. 1418곳 중 216곳에 `variant`, 32곳에 `skip` 인수가 있다. 반복, 헬퍼, 생략 조건과 변형은 실행 수를 바꿀 수 있다. 이 수치는 테스트 결과를 나타내지 않는다.

| 파일 | `test` | `testGesture` | `testWidgets` |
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
