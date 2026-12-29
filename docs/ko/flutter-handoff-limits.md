[English](../en/flutter-handoff-limits.md) | [简体中文](../zh-CN/flutter-handoff-limits.md) | 한국어

# Flutter 분기를 찾지 못한 입력

[일치하지 않은 위치별 수신자와 외부 구현 확인](flutter-implementation-unread.md).

[값 경로](flutter-handoffs.md) · [연결 규칙](flutter-handoff-fields.md) · [누락 경로](flutter-handoff-limits.md) · [추가 피연산자](flutter-handoff-operands.md) · [변화 추적](flutter-handoff-cases.md) · [앞선 집계](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

`24,194`개 중 `5,802`개 위치의 `grade`가 `none`이다. 결론을 내리기 전에 `input`을 [공개 매개변수](flutter-input-paths.md)와 맞추고 다른 열을 확인한다. `usePath`도 없는 `2,176`개는 인터페이스나 외부 소유자를 먼저 확인한다. 메서드 `2,031`개, 생성자 `129`개, 세터 `10`개, 함수 `6`개의 매개변수다.

| `use` | 전체 미일치 | 위젯 집합 | 다음 확인 |
| --- | --- | --- | --- |
| `use` | 2,931 | 377 | 위젯 위치에서 `81`개는 `localCall`, `6`개는 `call`, `290`개는 다른 사용이다. 등록, 호출, 반환을 구분한다. |
| `aux` | 496 | 0 | 보조 코드가 화면 상태를 고르지 않고 객체만 비교할 수 있다. |
| `guard` | 188 | 12 | 두 앱 생성자의 [Material 격자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L1150)와 두 위젯 앱 생성자의 [검사기, 관련 빌더 세 개와 배너](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1756)다. 단언 모드를 보존한다. |
| `other` | 11 | 0 | 모바일 분석에 포함하기 전에 단위 범위를 확인한다. |
| `none` | 2,176 | 28 | 아래의 계약, 무시된 입력, 스텁과 동명 값을 살핀다. |

## 사용 경로가 없는 위젯 위치 28개

[필드 검토](flutter-field-review.md)와 함께 본다. 생성자 위치를 세므로 기본 진입점과 라우터 진입점을 각각 포함할 수 있다. SDK 외부에서 공개 필드를 읽을 수도 있다. 관측하지 못한 효과는 `unverified`로 둔다.

| 입력 | 위치 | 근거와 구별할 변화 |
| --- | --- | --- |
| [`useInheritedMediaQuery`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L369) | 6 | `CupertinoApp`, `MaterialApp`, `WidgetsApp`의 두 진입점이다. SDK가 무시한다고 표시한다. 바깥 뷰를 별도로 변경한다. |
| [`YearPicker.initialDate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) | 1 | 무시한다. `selectedDate`를 고정한 다음 그 값만 바꾼다. |
| [`LayoutBuilder.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L232), `SliverLayoutBuilder.builder` | 2 | 추상 빌더 계약을 읽는다. 각 종류의 실제 수신자, 제약과 빌더 호출을 확인한다. |
| [`PreferredSize.preferredSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L3048) | 1 | 앱 바의 선택된 구현과 위쪽 여백을 포함한 높이를 확인한다. |
| [`PlatformSelectableRegionContextMenu.child`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L31) | 1 | 입출력 스텁이 자식을 받는다. 플랫폼 선택과 사용 시점의 실패를 확인한다. |
| [`checkerboardRasterCacheImages`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L180), [`checkerboardOffscreenLayers`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L258) | 8 | 두 스타일 앱 각각의 두 생성자에 두 위치씩 있다. 엔진 진단을 독립 확인한다. |
| [`NavigationRailDestination.indicatorColor`와 `indicatorShape`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1110) | 2 | [레일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L484)은 자체 값, 테마와 기본값을 읽은 다음 [두 값을 조건부 전달](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L526)한다. 출처마다 다른 값을 주고 목적지만 바꾼다. |
| [`CupertinoCheckbox.inactiveColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/checkbox.dart#L110) | 1 | 지원 중단 예정이다. [해석된 채움](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/checkbox.dart#L419)이 동명의 페인터 필드로 간다. 상태별 채움만 따로 바꾼다. |
| [`CupertinoTextField.onTapUpOutside`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L279) | 2 | [테두리 없는 진입점](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L419)도 포함한다. 바깥 누름과 뗌을 구분해 기록한다. |
| [`FormField.errorBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L525) | 1 | 같은 검증 오류에서 기본 폼 필드와 [자체 인수를 캡처하는 하위 클래스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L223)를 비교한다. |
| [`GestureDetector.onTapMove`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L244) | 1 | 탭 이동, 취소, 드래그 콜백을 나눈다. |
| [`RawScrollbar.pressDuration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1023) | 1 | 영과 양수 지연을 비교하고 실제 발화한 인식기를 기록한다. |
| [`Stepper.margin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L222) | 1 | [테스트 참조](flutter-field-review.md)가 있다. [`stepIconMargin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L792)을 고정하고 콘텐츠 사각형을 비교한다. |

## 이전에 일치한 30개 대조

기존 모바일 일치 `4,304`개 중 `4,240`개는 `symbol` 이내로 이어진다. `7`개는 계산, `27`개는 보조 코드가 필요하며 `30`개는 이번 목표에 도달하지 않는다. 첫 조사에서는 입력을 담는 하위 트리의 필드나 단언 내부 참조도 포함했다. 검토를 위해 그 연결을 유지한다.

| 기존 검사 | 위치 | 빠진 단계 |
| --- | --- | --- |
| [`cb46802`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L99) · [`cb46807`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L143) | 2 | 두 생성자의 `InteractiveViewer.boundaryMargin`이다. 직접 검사는 단언 안에 있다. |
| [`cb08797`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L1150) · [`cb41898`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1758) · [`cb41902`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1771) | 6 | 단언이 켜진 경우의 격자, 검사기와 배너다. |
| [`cb02104`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/adaptive_text_selection_toolbar.dart#L212) · [`cb08692`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart#L300) · [`cb53854`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L219) | 4 | 도구 모음과 시스템 메뉴 입력은 상태 객체다. 여기서 뽑은 메뉴 항목을 확인한다. |
| [`cb10708`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L303) · [`cb10709`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L305) · [`cb15877`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_date_picker_form_field.dart#L74) · [`cb15892`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_date_picker_form_field.dart#L220) | 5 | 날짜 경계 두 쌍과 달력 위임 객체다. `dateOnly` 결과를 추적한다. |
| [`cb42263`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5079) · [`cb46612`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1220) | 3 | `Positioned`와 `AnimatedPositioned`의 사각형 성분을 뽑는다. |
| [`cb46461`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L1209) | 1 | `Image.network`의 공급자가 `webHtmlElementStrategy`를 감싼다. 결과 이미지 식별자를 별도로 확인한다. |
| [`cb47127`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L675) · [`cb50093`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L620) | 2 | `Localizations.override`는 컨텍스트에서 로캘을 얻는다. `Router.withConfig`는 설정에서 공급자를 고른다. |
| [`cb53216`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L921) | 7 | 슬리버 빌더가 위임 객체로 들어간다. 예상 자식 수는 별도로 계산한다. |
