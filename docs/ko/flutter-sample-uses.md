[English](../en/flutter-sample-uses.md) | [简体中文](../zh-CN/flutter-sample-uses.md) | 한국어

# Flutter 공식 예제와 테스트의 입력 사용

[프레임워크 참조](flutter-consumers.md) · [사례](flutter-use-scenarios.md) · [호스트 근거](flutter-host-evidence.md)

[Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) · [예제](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/pubspec.yaml) · [테스트](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/flutter_test_config.dart) · [도구 체인](flutter-consumers.md)

두 원문 검사는 프레임워크 참조 집계와 분리했다. 같은 분석기와 스냅샷으로 라이브러리 바깥의 사용처를 찾는다. 동작의 독립 검증이나 제품 지원 측정은 할 수 없다. 예제·테스트 실행과 앱 빌드는 하지 않았다.

## 원문 통제

1. 고정 커밋의 `packages/flutter/examples/api/lib`와 `packages/flutter/test` 아래 Dart 단위를 모두 선택한다. 파일 바이트를 아카이브와 대조한다. 상대 경로, 패키지 경계와 [참조된 레이어 예제](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/examples/layers/rendering/custom_coordinate_systems.dart#L1)를 보존한다. 프레임워크 695개 단위, 원래 임베더 매핑, 공식 SDK 도우미와 워크스페이스 잠금 파일로 확인한 의존성 원문을 사용한다. 생성 데이터는 비공개로 유지한다.
2. 오류 진단이 있는 단위는 거부하고 나머지 진단을 보고한다. 패키지 밖에 테스트를 격리하고 상대 경로 예제를 빼면 오류 2개와 경고 2,481개가 발생했다. 원래 원문 배치를 복구하면 억제 설정 없이 두 종류가 사라졌다. 표는 선택한 단위에 한정한다. [별도 엔진 진단](flutter-declarations.md)은 유지한다.
3. 대상 식별자와 연산 규칙을 유지한다. 외부 사용 여부는 형식 인자의 `S`와 나머지 선언의 `B`로 본다. 선언 언급이나 단언만으로는 표시하지 않는다. 실행을 건너뛸 테스트도 클로저와 도우미 코드를 포함한다. 두 표지를 따로 보존한다.

| 관측 | 예제 | 테스트 |
| --- | --- | --- |
| Dart | 581 | 998 |
| 오류 / 경고 | 0 / 0 | 0 / 0 |
| `deprecated_member_use` | 553 | 1022 |
| `todo` | 11 | 63 |
| 전체 참조 기록 | 57659 | 725371 |
| 기존 수집기 대응 참조 | 55216 | 695275 |
| 추가 색인 참조 | 2407 | 29473 |
| 암묵 생성자 | 16 | 499 |
| 종류 충돌 | 20 | 112 |
| 색인 밖 | 0 | 12 |
| 기존 수집기 대응 식별자 | 4706 | 19044 |
| 외부 사용 표지 | 3874 | 16940 |
| 그중 형식 인자 | 1977 | 7723 |
| 그중 다른 선언 | 1897 | 9217 |
| 단축 표기 포함 생성된 생성자 종류 | 665 | 1595 |

예제의 수신자 없는 `runApp` 위치 581개는 [프레임워크 진입점](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1832)에 연결된다. 라이브러리 폐기 예정 진단은 Material 495개, Cupertino 58개다. 이 예제는 내장 SDK와 함께 본다. [독립 패키지 분석](flutter-package-deltas.md)은 별도 식별자를 쓴다. 테스트 원문에는 수신자 없는 `testWidgets` 14,081곳, `test` 2,836곳과 `expect` 77,492곳이 있다. 구문 위치 기준이다. 반복문으로 여러 테스트가 등록되거나 조건에 따라 건너뛸 수 있다.

## 라이브러리에서 연결되지 않은 경우

[프레임워크 집계](flutter-consumers.md)의 `N`으로 한정한다. 행마다 서로 다른 식별자를 나눈다. 같은 선언에 외부 위치가 둘이어도 한 번만 센다. 형식 인자가 전달돼도 필드까지 도달하지 않을 수 있다.

| 그룹 | N | 예제만 | 양쪽 | 테스트만 | 둘 다 없음 |
| --- | --- | --- | --- | --- | --- |
| `alias` | 3383 | 67 | 499 | 1405 | 1412 |
| `container` | 520 | 33 | 230 | 186 | 71 |
| `style` | 18 | 0 | 0 | 9 | 9 |
| `unclassified` | 6867 | 32 | 184 | 1774 | 4877 |
| `value` | 10380 | 151 | 73 | 198 | 9958 |
| Σ | 21168 | 283 | 986 | 3572 | 16327 |

## 형식별 외부 근거

`E`와 `T`는 예제와 테스트의 외부 사용 표지 수다. `E+`와 `T+`는 프레임워크에 대응하는 본문 연산 또는 인자 전달이 없는 부분집합이다. 단언이나 다른 참조가 있을 수 있다. 마지막 두 열은 `N`과의 교집합이다.

| 그룹 | 선언 | E | T | E+ | T+ | E ∩ N | T ∩ N |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `dart-alias` | 346 | 0 | 0 | 0 | 0 | 0 | 0 |
| `dart-class` | 2359 | 0 | 0 | 0 | 0 | 0 | 0 |
| `dart-constructor` | 2132 | 692 | 1682 | 264 | 427 | 263 | 416 |
| `dart-enum-value` | 910 | 162 | 700 | 6 | 48 | 5 | 30 |
| `dart-field` | 18496 | 528 | 2827 | 227 | 302 | 224 | 283 |
| `dart-function` | 133 | 24 | 89 | 10 | 42 | 9 | 28 |
| `dart-getter` | 2988 | 159 | 1262 | 15 | 364 | 14 | 350 |
| `dart-library-getter` | 21 | 3 | 5 | 0 | 0 | 0 | 0 |
| `dart-library-setter` | 2 | 1 | 2 | 0 | 1 | 0 | 0 |
| `dart-method` | 7101 | 306 | 2320 | 57 | 820 | 53 | 799 |
| `dart-parameter` | 12398 | 1977 | 7723 | 936 | 3471 | 699 | 2613 |
| `dart-setter` | 571 | 13 | 226 | 1 | 30 | 1 | 30 |
| `dart-variable` | 207 | 9 | 104 | 2 | 29 | 1 | 9 |
| Σ | 47664 | 3874 | 16940 | 1518 | 5534 | 1269 | 4558 |

## 저장된 상세값의 외부 사용처

연결된 필드 집합에 본문 읽기가 없는 인자에서 찾은 [필드 122개](flutter-field-review.md) 중 예제는 5개, 테스트는 37개를 읽는다. 세 필드는 양쪽에 있다. 표는 각 예제와 테스트의 첫 읽기를 연결한다. 위젯에서 값을 읽는 테스트는 생성만 확인할 수 있다.

| 필드 | 예제 | 테스트 |
| --- | --- | --- |
| [`foundation.Summary.text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L117) | — | [21](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/annotations_test.dart#L21) |
| [`foundation.Category.sections`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L50) | — | [12](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/annotations_test.dart#L12) |
| [`foundation.DocumentationIcon.url`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L80) | — | [16](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/annotations_test.dart#L16) |
| [`foundation.DiagnosticsBlock.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3535) | — | [369](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/assertions_test.dart#L369) |
| [`gestures.ScaleStartDetails.kind`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/scale.dart#L144) | — | [1841](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/scale_test.dart#L1841) |
| [`gestures.TapMoveDetails.delta`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap.dart#L128) | — | [1121](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/tap_test.dart#L1121) |
| [`material.Stepper.margin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L350) | — | [1173](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1173) |
| [`material.ControlsDetails.onStepContinue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L87) | [35](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/material/stepper/stepper.controls_builder.0.dart#L35) | [320](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L320) |
| [`material.ControlsDetails.onStepCancel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L92) | [39](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/material/stepper/stepper.controls_builder.0.dart#L39) | [324](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L324) |
| [`rendering.RenderSliverPinnedPersistentHeader.showOnScreenConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L417) | — | [137](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/sliver_persistent_header_test.dart#L137) |
| [`services.AssetMetadata.main`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_manifest.dart#L163) | — | [66](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/asset_manifest_test.dart#L66) |
| [`services.RawKeyEventDataAndroid.repeatCount`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_android.dart#L151) | — | [1386](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/raw_keyboard_test.dart#L1386) |
| [`widgets.DismissUpdateDetails.direction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L241) | — | [56](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L56) |
| [`widgets.DismissUpdateDetails.reached`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L244) | — | [57](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L57) |
| [`widgets.DismissUpdateDetails.previousReached`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L250) | — | [58](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L58) |
| [`widgets.DismissUpdateDetails.progress`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L259) | — | [59](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L59) |
| [`widgets.DraggableDetails.wasAccepted`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L589) | — | [1723](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L1723) |
| [`widgets.DraggableDetails.velocity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L593) | — | [1724](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L1724) |
| [`widgets.DraggableDetails.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L597) | — | [1726](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L1726) |
| [`widgets.DragTargetDetails.data`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L606) | [80](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/drag_target/draggable.0.dart#L80) | [117](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L117) |
| [`widgets.DragTargetDetails.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L610) | — | [83](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L83) |
| [`widgets.PageRouteBuilder.maintainState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L149) | — | [52](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/test_page_tester_test.dart#L52) |
| [`widgets.RouteBarrierDetails.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2872) | — | [2874](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/routes_test.dart#L2874) |
| [`widgets.RouteBarrierDetails.barrierLabel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2878) | — | [2876](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/routes_test.dart#L2876) |
| [`widgets.RouteBarrierDetails.barrierDismissible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2883) | — | [2875](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/routes_test.dart#L2875) |
| [`widgets.EditableTextTapUpOutsideIntent.focusNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L434) | [92](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/text_editing_intents/editable_text_tap_up_outside_intent.0.dart#L92) | — |
| [`widgets.EditableTextTapUpOutsideIntent.pointerUpEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L437) | [85](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/text_editing_intents/editable_text_tap_up_outside_intent.0.dart#L85) | — |
| [`widgets.TwoDimensionalScrollView.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L150) | — | [114](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L114) |
| [`widgets.TwoDimensionalScrollView.delegate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L83) | — | [111](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L111) |
| [`widgets.TwoDimensionalScrollView.cacheExtent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L90) | — | [112](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L112) |
| [`widgets.TwoDimensionalScrollView.cacheExtentStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L97) | — | [113](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L113) |
| [`widgets.TwoDimensionalViewport.verticalOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L181) | — | [152](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L152) |
| [`widgets.TwoDimensionalViewport.verticalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L192) | — | [153](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L153) |
| [`widgets.TwoDimensionalViewport.horizontalOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L203) | — | [150](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L150) |
| [`widgets.TwoDimensionalViewport.horizontalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L214) | — | [151](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L151) |
| [`widgets.TwoDimensionalViewport.mainAxis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L222) | — | [154](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L154) |
| [`widgets.TwoDimensionalViewport.cacheExtent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L229) | — | [1016](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_scroll_view_test.dart#L1016) |
| [`widgets.TwoDimensionalViewport.cacheExtentStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L236) | — | [1017](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_scroll_view_test.dart#L1017) |
| [`widgets.TwoDimensionalViewport.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L242) | — | [159](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L159) |

컨트롤 예제는 두 콜백을 [별개 버튼](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/material/stepper/stepper.controls_builder.0.dart#L35)에 연결한다. [드래그 예제](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/drag_target/draggable.0.dart#L80)는 전달 데이터를 읽는다. [바깥 탭 예제](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/text_editing_intents/editable_text_tap_up_outside_intent.0.dart#L92)는 포커스 노드를 쓴다. 전달, 결과 상태와 프레임을 나눠 본다. [여백 테스트](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1169)의 지역 변수는 `Stepper`다. [기대값 확인](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1173)에서 필드를 비교해도 [콘텐츠 기하](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L797)는 확정되지 않는다.
