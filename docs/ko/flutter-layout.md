[English](../en/flutter-layout.md) | [简体中文](../zh-CN/flutter-layout.md) | 한국어

# Flutter 레이아웃 근거

[3.50.4 고정 자료](flutter-audit.md)와 [568638c37](https://github.com/de-novo/dui/tree/568638c37e5da9134dac06fdca498568f943c645)의 DUI 규칙을 쓴다. 부모 제약, 자식이 반환한 크기, 부모가 준 위치 순으로 비교한다. 그리기·입력·의미 경계는 나눈다. [스크롤 기하](flutter-scroll.md), [텍스트 지표](flutter-text.md), [공식 배치 안내](https://docs.flutter.dev/ui/layout/constraints)를 함께 본다. 수치 사례는 향후 검사용 계산값이다. 여기서 측정한 결과는 없다.

## 배치를 다루는 경로

[W16–W31](flutter-widget-scenarios.md)의 생성자 인자와 수신 경로 표기를 따로 센다. 직접 경로는 구체 위젯 이름을 쓴 경로다. 경로 뒤의 열은 [행렬 결과](flutter-declarations.md)에 따라 직접 표기를 나눈다. 마지막 열은 추가 위젯·상위 경로 쌍이다. 수신자가 해석된 상위 타입이고 상속 멤버가 같은 접근 방식으로 동일 선언에 연결돼야 한다.

| ID | 타입 | 생성자 | 인자 | 직접 경로 보유 | 직접 경로 | 목적지 | 사유 | 기타 | 상속 쌍 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| W16 | 9 | 13 | 54 | 9 | 25 | 19 | 6 | 0 | 0 |
| W17 | 7 | 7 | 39 | 6 | 21 | 16 | 0 | 5 | 3 |
| W18 | 7 | 7 | 42 | 4 | 14 | 11 | 2 | 1 | 20 |
| W19 | 8 | 14 | 82 | 8 | 26 | 22 | 4 | 0 | 0 |
| W20 | 7 | 8 | 52 | 6 | 29 | 23 | 6 | 0 | 0 |
| W21 | 6 | 6 | 23 | 4 | 11 | 8 | 1 | 2 | 0 |
| W22 | 5 | 5 | 13 | 0 | 0 | 0 | 0 | 0 | 0 |
| W23 | 5 | 10 | 82 | 5 | 12 | 10 | 1 | 1 | 0 |
| W24 | 6 | 7 | 48 | 4 | 10 | 6 | 2 | 2 | 0 |
| W25 | 7 | 14 | 251 | 5 | 17 | 6 | 8 | 3 | 26 |
| W26 | 6 | 19 | 121 | 5 | 6 | 1 | 4 | 1 | 0 |
| W27 | 6 | 6 | 19 | 4 | 5 | 3 | 2 | 0 | 0 |
| W28 | 5 | 5 | 36 | 2 | 6 | 2 | 3 | 1 | 7 |
| W29 | 4 | 4 | 14 | 2 | 3 | 1 | 2 | 0 | 0 |
| W30 | 5 | 5 | 29 | 4 | 11 | 5 | 5 | 1 | 0 |
| W31 | 4 | 6 | 75 | 3 | 17 | 12 | 2 | 3 | 0 |
| Σ | 97 | 136 | 980 | 71 | 213 | 145 | 48 | 20 | 56 |

추가 56쌍 중 34쌍에 목적지가 있다. 위젯 8개가 기존 상위 표기 30개를 재사용한다. `Row`와 `Column`은 각각 9개, `Center` 3개, `Expanded` 2개, `ListView`와 `GridView` 각각 9개, `CustomScrollView` 8개, `NestedScrollViewViewport` 7개다. 타입 97개 중 71개는 직접 경로, 6개는 상위 후보만 있고 20개는 둘 다 없다. 상위 일치는 확인할 정규화 후보이며 제품 생산자가 실제로 보내는 수신 타입은 별도 확인이 필요하다.

[인자 흐름](flutter-values.md)으로 보면 980건은 이름 일치 257건, 선언 필드 일치 85건, 단순 전달 19건, 파생 전달 12건, 그 외 필드 604건과 그 외 사용 3건이다. 마지막 3건은 [`Positioned.directional`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4992)의 `textDirection`, `start`, `end`다. 방향 분기를 확인한 뒤 실제 어느 변에 값이 가는지 본다. 동명 경로나 전달만으로 전체 지원을 증명할 수 없다.

## 뷰와 환경

[`MediaQueryData` 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L205) 27개는 직접 생성 기준이다. [`fromView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L303)는 뷰·플랫폼 정보를 쓴다. 실제 재정의 경로를 남긴다. 물리 길이는 원본 픽셀 비율로 논리 값으로 한 번만 변환한다. 원래 단위와 기준 뷰를 남긴다. 비율을 모르면 조용히 1을 넣지 않는다.

| 입력 | 로컬·상속 기본값 | 검사 |
| --- | --- | --- |
| `size`, `devicePixelRatio` | `Size.zero`, `1.0` | 창·뷰·로컬 크기를 비교한다. |
| `padding`, `viewInsets`, `systemGestureInsets`, `viewPadding` | `EdgeInsets.zero` | 시스템 UI, 키보드, 제스처 예약과 소모한 변을 구분한다. |
| `textScaleFactor`, `textScaler` | `1.0`, `_kUnspecifiedTextScaler` | 이전 입력과 실제 배율 함수를 나눈다. |
| `platformBrightness`, `navigationMode` | `Brightness.light`, `NavigationMode.traditional` | 밝기와 탐색을 따로 바꾼다. |
| `alwaysUse24HourFormat`, `accessibleNavigation`, `invertColors`, `highContrast`, `onOffSwitchLabels`, `disableAnimations`, `reduceMotion`, `boldText`, `supportsAnnounce`, `supportsShowingSystemContextMenu` | `false` | 스위치마다 사용 위젯과 대체 동작을 확인한다. |
| `gestureSettings`, `displayFeatures` | `const DeviceGestureSettings(touchSlop: kTouchSlop)`, `const <ui.DisplayFeature>[]` | 터치 허용 거리, 경첩·접힘과 선택 창을 기록한다. |
| `lineHeightScaleFactorOverride`, `letterSpacingOverride`, `wordSpacingOverride`, `paragraphSpacingOverride`, `displayCornerRadii` | `null` | 재정의 없음, 명시한 영과 주어진 값을 나눈다. |

[`SafeArea`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/safe_area.dart#L112)는 기본적으로 모든 변이 켜져 있고 최소값은 영이며 패딩을 쓴다. 변별로 활성 시 패딩, 비활성 시 영을 주어진 최소값과 비교해 더 큰 값을 쓴다. `maintainBottomViewPadding`은 하단 값의 출처를 바꾼다. 소비 후 하위 미디어 쿼리를 확인한다. `SliverSafeArea`에는 이 하단 스위치가 없다.

## 박스 크기와 위치 결정

[박스 생성자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L100)의 두 최소값은 기본 0, 두 최대값은 양의 무한대다. 각 축의 범위는 음수가 아니고 순서가 맞아야 하며 실제 자식 크기는 유한해야 한다. [디버그 검증](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L548)으로 무제한 허용과 무한 크기 강제를 구분한다. 양 끝이 같으면 고정, 최소값이 영이면 느슨한 제약이다. 0에서는 둘 다 맞을 수 있다.

| 타입 | 값 |
| --- | --- |
| `painting.Axis` | `horizontal`, `vertical` |
| `painting.VerticalDirection` | `up`, `down` |
| `dart:ui.TextDirection` | `rtl`, `ltr` |
| `rendering.MainAxisSize` | `min`, `max` |
| `rendering.MainAxisAlignment` | `start`, `end`, `center`, `spaceBetween`, `spaceAround`, `spaceEvenly` |
| `rendering.CrossAxisAlignment` | `start`, `end`, `center`, `stretch`, `baseline` |
| `rendering.FlexFit` | `tight`, `loose` |
| `rendering.StackFit` | `loose`, `expand`, `passthrough` |
| `rendering.WrapAlignment` | `start`, `end`, `center`, `spaceBetween`, `spaceAround`, `spaceEvenly` |
| `rendering.WrapCrossAlignment` | `start`, `end`, `center` |
| `dart:ui.TextBaseline` | `alphabetic`, `ideographic` |
| `dart:ui.Clip` | `none`, `hardEdge`, `antiAlias`, `antiAliasWithSaveLayer` |
| `painting.BoxFit` | `fill`, `contain`, `cover`, `fitWidth`, `fitHeight`, `none`, `scaleDown` |

- [`Row`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5713)와 [`Column`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5905)은 `Flex` 축을 고정한다. 기본은 `start`, `max`, `center`, `down`과 간격 0이다. 필요할 때 텍스트 방향을 해석한다. [`Flexible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5948)은 기본 비율 1에 느슨한 채움이다. [`Expanded`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6039)는 고정 채움이다. [비가변 자식 제약](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L873), [무제한 진단](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1103), [공간 배분](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1197)을 따로 본다.
- [`Stack`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4762)은 기본 `AlignmentDirectional.topStart`, `StackFit.loose`와 `Clip.hardEdge`를 쓴다. 일반 자식이나 부모 경계로 [스택 크기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/stack.dart#L622)를 정한 뒤 [지정 위치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/stack.dart#L539)를 확인한다. 기하 넘침과 자식 밖에 그린 그림자를 구분한다.
- [`Wrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6098)은 기본 가로로 항목·줄 간격이 영이다. 패딩 후 줄 폭을 본다. [`Align`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2493)의 기본은 중앙이며 크기 계수는 자식 크기에 곱한다. [비율 박스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3268)는 자식 제약에 가용 공간을 쓴다. 계수의 기준을 구분한다.
- [`FittedBox`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2122)는 기본 `contain`, 중앙과 잘림 없음을 쓴다. 정렬·잘림 전에 [원본과 목적 사각형](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_fit.dart#L146)을 비교한다. 그리기 변환 후에도 부모 배치는 같을 수 있다.

## 수치 검산

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| G01 | 물리 `1080 × 2400`, 비율 3에서 물리 크기는 고정하고 비율 2로 바꾼다. | 논리 `360 × 800` 다음 `540 × 1200`이다. 논리 크기 고정으로도 반복한다. 배치와 픽셀 반올림을 나눈다. <a id="case-g01"></a> |
| G02 | 하단 패딩 0, 뷰 패딩 24, 최소 8이다. 하단 보존을 바꾸고 해당 변을 끈다. | 8, 24, 8을 기대한다. 재정의를 지운 뒤 중첩 패딩을 본다. <a id="case-g02"></a> |
| G03 | 부모 폭 `[80, 160]`에서 제약 박스에 20, 100, 220을 요청한다. | 폭은 80, 100, 160이다. 최대 무제한과 제한 박스로 반복한다. 열린 축에서만 제한되는지 본다. <a id="case-g03"></a> |
| G04 | `Row` 폭 300, 고정 자식 60, 간격 두 곳 12씩, 고정 채움 비율 1과 2다. | 남은 216에서 72와 144를 준다. 마지막을 느슨하게 해 100을 고르면 남는 44의 정렬별 위치를 본다. <a id="case-g04"></a> |
| G05 | 무제한 주축에 영이 아닌 비율의 자식을 둔다. | 디버그에서 `max` 또는 고정 채움이면 실패를 예상한다. `min`과 느슨한 채움에서 자식 크기의 유한성을 본다. <a id="case-g05"></a> |
| G06 | 폭 240인 `Stack`에 `start = 20`과 `end = 30`을 주고 자식 폭은 생략한다. 방향을 반전한다. | 자식 폭은 190이다. 왼쪽은 `ltr`에서 20, `rtl`에서 30이다. 폭까지 주는 조합은 반례다. <a id="case-g06"></a> |
| G07 | 각 48인 두 항목에 간격 4를 둔다. 가용 폭을 99, 100, 101로 바꾼다. | 줄 수는 2, 1, 1이다. 자식 지표를 먼저 고정한 뒤 글자 확대와 함께 반복한다. <a id="case-g07"></a> |
| G08 | 최대 240인 느슨한 제약에서 폭 80 자식에 계수 0.5인 `Align`을 쓴다. `FractionallySizedBox`와 비교한다. | 첫 부모 폭은 40이고 넘칠 수 있다. 둘째 자식 제약은 고정 폭 120이다. 두 반환 폭과 위치를 본다. <a id="case-g08"></a> |
| G09 | 원본 `200 × 100`, 대상 `100 × 100`이다. 중앙의 맞춤과 채움을 비교한다. | 맞춤은 위 25를 두고 `100 × 50`이다. 채움은 원본 50부터 중앙 `100 × 100`을 대응한다. 실제 넘침과 클립을 따로 본다. <a id="case-g09"></a> |
| G10 | 고정 `120 × 120`에 종횡비 2를 요청하고 같은 최대의 느슨한 제약으로 반복한다. | 고정이면 `120 × 120`이다. 느슨하면 `120 × 60`을 기대한다. 양축 무제한은 진단 사례로 둔다. <a id="case-g10"></a> |

## DUI 경로 대조

[등록 입력](../../rules/input/native-inputs/flutter.v1.json)과 [주변 정보](../../rules/input/native-surroundings.v1.json)에서 시작한다. G02는 [여백 계산](../../crates/dui-native-map/src/placement/viewport/insets.rs)의 변 선택과 최소값을 본다. G03은 [`limitWhenOpen`](../../crates/dui-native-map/src/flutter/placement.rs)에 축 제약 여부가 참·거짓·누락일 때를 확인한다. 정보 누락과 무제한 확정은 구분해야 한다.

G04–G06에서는 `gap`, `grow`, `flexBasis`, 최소값, `position`과 실제 물리 변을 본다. GPUI 비교 전 [공통 배치](../../crates/dui-layout/src/engine/layout_pass.rs)를 독립 Flutter 크기·위치와 대조한다. 호스트에서 입력 해석용으로 받은 값으로 같은 계산을 독립 검증할 수 없다. 최종 경계만 있으면 기하 비교로 보고하고 소스 재구성은 미확인으로 둔다.
