[English](../en/flutter-enums.md) | [简体中文](../zh-CN/flutter-enums.md) | 한국어

# Flutter 열거형의 값 범위와 기본값

[매개변수 조회](flutter-arguments.md) · [생성 경로](flutter-construction.md) · [API 대조](flutter-index.md) · [시나리오](flutter-argument-cases.md)

Flutter 3.50.4 [원본 고정판](flutter-declarations.md)에서 해석한 열거형 요소로 결합한다. 공개 이름을 선언 순서대로 보존한다. 소유 타입 224개, 공개 이름 910개 중 221개 타입의 공개 이름 887개가 보관한 API 페이지에 있다. 나머지 3개 타입의 이름 23개는 선택한 내보내기 범위 밖이다. `U`는 이 타입을, `†`는 타입이나 값 자체의 사용 중단 표시를 뜻한다. 타입에 걸린 제한은 모든 값에 적용한다.

선언 순서는 [Dart 열거형 규칙](https://dart.dev/language/enums)을 따른다. 순번은 이 SDK 기준이다. 판본 간 비교에는 이름과 SDK 판본을 남긴다. 플랫폼 채널이나 생성자, 컨트롤 상태가 받는 집합은 더 작을 수 있다. null 입력은 타입과 분기를 별도로 확인한다.

## 열 읽기

- 직접 열은 185개 타입의 최상위 열거형 매개변수 1,828개를 센다. 생성자 1,192개, 메서드 595개, 함수 40개, 라이브러리 세터 1개다. 필수 입력은 399개다.
- 중첩 열은 다른 위치 128곳에서 25개 타입이 등장하는 130건이다. 컬렉션·제네릭 인수, 함수 입력·반환, 레코드 필드를 재귀적으로 따라가며 반복도 센다. 콜백 결과와 인수를 만드는 주체는 다르다. 어느 열에도 없는 타입은 31개다. 읽기, 필드, 프로토콜 사용을 따로 확인한다.
- 기본값은 상위 매개변수와 리디렉션을 따라간 뒤 값별 직접 매개변수를 센다. 111개 타입의 값 139개에 기본값 위치 706곳이 있다. 자체 587곳, 상속 114곳, 팩터리 대상 5곳이다. 그 밖의 선택 위치는 자체 기본식 없음 648곳, 상위 매개변수까지 기본식 없음 53곳, 팩터리 대상에도 없음 8곳이다. 마지막 14곳은 구현을 확인한다.

## 따로 판정할 이름

| 출처 | 판정 |
| --- | --- |
| [`ContentSensitivity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L37) | [페이지](https://api.flutter.dev/flutter/services/ContentSensitivity.html)는 인덱스 3에 `_unknown`도 보여 준다. 라이브러리 밖에서도 `values` 안의 이 객체를 볼 수 있다. 이름은 비공개다. [서비스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L97)는 인덱스를 보내며 이 특수값을 읽으면 `UnsupportedError`를 던진다. 잘못된 인덱스와 null 응답은 구분한다. |
| [`SelectionChangedCause.scribble`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1266) | `stylusHandwriting`을 가리키는 사용 중단 상수다. 원래 접근 경로와 값 하나를 보존한다. |
| [`MaterialState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material_state.dart#L68) · [`WidgetState.any`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L225) | 타입 별칭은 `WidgetState`로 해석된다. 두 번째 이름은 `WidgetStatesConstraint` 타입이며 조건으로 쓰인다. 둘 다 값 목록을 늘리지 않는다. |
| [`Navigator`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L1606) | 두 [라우트 상수](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L1278)를 따라간다. 이 생성자에서 일반 포커스 탐색 기본값은 `parentScope`, 방향 탐색은 `stop`이다. 라우트 재정의는 따로 확인한다. |

## animation

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`AnimationBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L47) | `normal` · `preserve` | 3 | 0 | `normal` × 1 · `preserve` × 1 |
| [`AnimationStatus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation.dart#L21) | `dismissed` · `forward` · `reverse` · `completed` | 1 | 11 | — |

## cupertino

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`CupertinoButtonSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L20) | `small` · `medium` · `large` | 3 | 0 | `large` × 3 |
| [`CupertinoDatePickerMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L159) | `time` · `date` · `dateAndTime` · `monthYear` | 1 | 0 | `dateAndTime` × 1 |
| [`CupertinoListSectionType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_section.dart#L107) | `base` · `insetGrouped` | 0 | 0 | — |
| [`CupertinoTimerPickerMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L2135) | `hm` · `ms` · `hms` | 1 | 0 | `hms` × 1 |
| [`CupertinoUserInterfaceLevelData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/interface_level.dart#L9) | `base` · `elevated` | 1 | 0 | — |
| [`DatePickerDateOrder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/localizations.dart#L44) | `dmy` · `mdy` · `ymd` · `ydm` | 1 | 0 | — |
| [`DatePickerDateTimeOrder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/localizations.dart#L20) | `date_time_dayPeriod` · `date_dayPeriod_time` · `time_dayPeriod_date` · `dayPeriod_time_date` | 0 | 0 | — |
| [`ExpansionTileTransitionMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/expansion_tile.dart#L41) | `fade` · `scroll` | 1 | 0 | `fade` × 1 |
| [`NavigationBarBottomMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L27) | `automatic` · `always` | 2 | 0 | `automatic` × 1 |
| [`OverlayVisibilityMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L79) | `never` · `editing` · `notEditing` · `always` | 7 | 0 | `never` × 2 · `editing` × 1 · `always` × 4 |
| [`RefreshIndicatorMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/refresh.dart#L182) | `inactive` · `drag` · `armed` · `refresh` · `done` | 1 | 1 | — |

## dart:ui

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`AppExitResponse`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2466) | `exit` · `cancel` | 0 | 1 | — |
| [`AppExitType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2479) | `cancelable` · `required` | 1 | 0 | — |
| [`AppLifecycleState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2329) | `detached` · `resumed` · `inactive` · `hidden` · `paused` | 7 | 1 | — |
| [`BlendMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L533) | `clear` · `src` · `dst` · `srcOver` · `dstOver` · `srcIn` · `dstIn` · `srcOut` · `dstOut` · `srcATop` · `dstATop` · `xor` · `plus` · `modulate` · `screen` · `overlay` · `darken` · `lighten` · `colorDodge` · `colorBurn` · `hardLight` · `softLight` · `difference` · `exclusion` · `multiply` · `hue` · `saturation` · `color` · `luminosity` | 34 | 0 | `srcOver` × 9 · `modulate` × 2 |
| [`BlurStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L3821) | `normal` · `solid` · `outer` · `inner` | 3 | 0 | `normal` × 1 |
| [`BoxHeightStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2764) | `tight` · `max` · `includeLineSpacingMiddle` · `includeLineSpacingTop` · `includeLineSpacingBottom` · `strut` | 12 | 0 | `tight` × 3 · `max` × 1 |
| [`BoxWidthStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2821) | `tight` · `max` | 12 | 0 | `tight` × 4 |
| [`Brightness`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart#L1072) | `dark` · `light` | 42 | 0 | `dark` × 2 · `light` × 8 |
| [`CheckedState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1083) | `none` · `isTrue` · `isFalse` · `mixed` | 4 | 0 | `none` × 1 |
| [`Clip`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1203) | `none` · `hardEdge` · `antiAlias` · `antiAliasWithSaveLayer` | 199 | 0 | `none` × 53 · `hardEdge` × 72 · `antiAlias` × 22 |
| [`ClipOp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6836) | `difference` · `intersect` | 1 | 0 | `intersect` × 1 |
| [`ColorSpace`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1787) | `sRGB` · `extendedSRGB` · `displayP3` | 3 | 0 | `sRGB` × 1 |
| [`DartPerformanceMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3160) | `balanced` · `latency` · `throughput` · `memory` | 2 | 0 | — |
| [`DisplayFeatureState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2776) | `unknown` · `postureFlat` · `postureHalfOpened` | 1 | 0 | — |
| [`DisplayFeatureType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2742) | `unknown` · `fold` · `hinge` · `cutout` | 1 | 0 | — |
| [`FilterQuality`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1008) | `none` · `low` · `medium` · `high` | 35 | 0 | `none` × 2 · `low` × 5 · `medium` × 13 |
| [`FontStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L12) | `normal` · `italic` | 9 | 0 | — |
| [`FramePhase`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2117) | `vsyncStart` · `buildStart` · `buildFinish` · `rasterStart` · `rasterFinish` · `rasterFinishWallTime` | 1 | 0 | — |
| [`Hyphens`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1330) | `manual` · `hidden` | 9 | 0 | `manual` × 5 |
| [`ImageByteFormat`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1846) | `rawRgba` · `rawStraightRgba` · `rawUnmodified` · `rawExtendedRgba128` · `png` | 1 | 0 | `rawRgba` × 1 |
| [`KeyEventDeviceType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/key.dart#L30) | `keyboard` · `directionalPad` · `gamepad` · `joystick` · `hdmi` | 5 | 0 | `keyboard` × 5 |
| [`KeyEventType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/key.dart#L7) | `down` · `up` · `repeat` | 1 | 0 | — |
| [`PaintingStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1183) | `fill` · `stroke` | 0 | 0 | — |
| [`PathFillType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2772) | `nonZero` · `evenOdd` | 0 | 0 | — |
| [`PathOperation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2796) | `difference` · `intersect` · `union` · `xor` · `reverseDifference` | 1 | 0 | — |
| [`PixelFormat`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1912) | `rgba8888` · `bgra8888` · `rgbaFloat32` · `rFloat32` | 3 | 0 | — |
| [`PlaceholderAlignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2840) | `baseline` · `aboveBaseline` · `belowBaseline` · `top` · `bottom` · `middle` | 4 | 0 | `bottom` × 2 |
| [`PointMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6805) | `points` · `lines` · `polygon` | 2 | 0 | — |
| [`PointerChange`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/pointer.dart#L7) | `cancel` · `add` · `remove` · `hover` · `down` · `move` · `up` · `panZoomStart` · `panZoomUpdate` · `panZoomEnd` | 1 | 0 | `cancel` × 1 |
| [`PointerDeviceKind`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/pointer.dart#L54) | `touch` · `mouse` · `stylus` · `invertedStylus` · `trackpad` · `unknown` | 53 | 27 | `touch` × 11 · `mouse` × 4 |
| [`PointerSignalKind`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/pointer.dart#L122) | `none` · `scroll` · `scrollInertiaCancel` · `scale` · `unknown` | 1 | 0 | — |
| [`SemanticsHitTestBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1165) | `defer` · `opaque` · `transparent` | 5 | 0 | `defer` × 1 |
| [`SemanticsInputType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L564) | `none` · `text` · `url` · `phone` · `search` · `email` | 5 | 0 | — |
| [`SemanticsRole`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L358) | `none` · `tab` · `tabBar` · `tabPanel` · `dialog` · `alertDialog` · `table` · `cell` · `row` · `columnHeader` · `dragHandle` · `spinButton` · `comboBox` · `menuBar` · `menu` · `menuItem` · `menuItemCheckbox` · `menuItemRadio` · `list` · `listItem` · `form` · `tooltip` · `loadingSpinner` · `progressBar` · `hotKey` · `radioGroup` · `status` · `alert` · `complementary` · `contentInfo` · `main` · `navigation` · `region` · `slider` | 7 | 0 | `none` × 1 · `dialog` × 2 |
| [`SemanticsValidationResult`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1665) | `none` · `valid` · `invalid` | 5 | 0 | `none` × 4 |
| [`StrokeCap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1083) | `butt` · `round` · `square` | 5 | 0 | — |
| [`StrokeJoin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1125) | `miter` · `round` · `bevel` | 0 | 0 | — |
| [`TargetPixelFormat`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1934) | `dontCare` · `rgbaFloat32` · `rFloat32` | 3 | 0 | `dontCare` × 3 |
| [`TextAffinity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2539) | `upstream` · `downstream` | 4 | 0 | `downstream` × 3 |
| [`TextAlign`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1297) | `left` · `right` · `center` · `justify` · `start` · `end` | 31 | 0 | `start` × 14 |
| [`TextBaseline`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1344) | `alphabetic` · `ideographic` | 65 | 1 | — |
| [`TextDecorationStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1426) | `solid` · `double` · `dotted` · `dashed` · `wavy` | 5 | 0 | — |
| [`TextDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2375) | `rtl` · `ltr` | 220 | 2 | `ltr` × 2 |
| [`TextLeadingDistribution`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1444) | `proportional` · `even` | 8 | 0 | `proportional` × 1 |
| [`TileMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4872) | `clamp` · `repeated` · `mirror` · `decal` | 10 | 0 | `clamp` × 7 |
| [`Tristate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1121) | `none` · `isTrue` · `isFalse` | 14 | 0 | `none` × 6 |
| [`VertexMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6536) | `triangles` · `triangleStrip` · `triangleFan` | 2 | 0 | — |
| [`ViewFocusDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3278) | `undefined` · `forward` · `backward` | 2 | 0 | — |
| [`ViewFocusState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3255) | `unfocused` · `focused` | 2 | 0 | — |

## foundation

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`DiagnosticLevel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L54) | `hidden` · `fine` · `debug` · `info` · `warning` · `hint` · `summary` · `error` · `off` | 43 | 0 | `debug` × 9 · `info` × 33 |
| [`DiagnosticsTreeStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L126) | `none` · `sparse` · `offstage` · `dense` · `transition` · `error` · `whitespace` · `flat` · `singleLine` · `errorProperty` · `shallow` · `truncateChildren` | 27 | 0 | `sparse` × 1 · `whitespace` × 1 · `singleLine` × 11 · `errorProperty` × 4 · `shallow` × 1 |
| [`FoundationServiceExtensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/service_extensions.dart#L12) | `reassemble` · `exit` · `connectedVmServiceUri` · `activeDevToolsServerAddress` · `platformOverride` · `brightnessOverride` | 0 | 0 | — |
| [`TargetPlatform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart#L53) | `android` · `fuchsia` · `iOS` · `linux` · `macOS` · `windows` | 15 | 2 | `android` × 4 |

## gestures

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`DragStartBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L42) | `down` · `start` | 50 | 0 | `down` × 1 · `start` × 49 |
| [`GestureDisposition`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L14) | `accepted` · `rejected` | 6 | 0 | — |
| [`GestureRecognizerState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L571) | `ready` · `possible` · `defunct` | 0 | 0 | — |
| [`MultitouchDragStrategy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L58) | `latestPointer` · `averageBoundaryPointers` · `sumAllPointers` | 2 | 0 | `latestPointer` × 1 |

## material

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`BottomNavigationBarLandscapeLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_navigation_bar.dart#L42) | `spread` · `centered` · `linear` | 3 | 0 | — |
| [`BottomNavigationBarType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_navigation_bar.dart#L25) | `fixed` · `shifting` | 3 | 0 | — |
| [`ButtonBarLayoutBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L46) | `constrained` · `padded` | 6 | 0 | `padded` × 2 |
| [`ButtonTextTheme`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L32) | `normal` · `accent` · `primary` | 7 | 0 | `normal` × 2 |
| [`CollapseMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/flexible_space_bar.dart#L20) | `parallax` · `pin` · `none` | 1 | 0 | `parallax` × 1 |
| [`DatePickerEntryMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date.dart#L390) | `calendar` · `input` · `calendarOnly` · `inputOnly` | 4 | 2 | `calendar` × 4 |
| [`DatePickerMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date.dart#L424) | `day` · `year` | 3 | 0 | `day` × 3 |
| [`DayPeriod`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time.dart#L14) | `am` · `pm` | 0 | 0 | — |
| [`DrawerAlignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/drawer.dart#L33) | `start` · `end` | 1 | 0 | — |
| [`DropdownMenuCloseBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L136) | `all` · `self` · `none` | 2 | 0 | `all` × 2 |
| [`DynamicSchemeVariant`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L19) | `tonalSpot` · `fidelity` · `monochrome` · `neutral` · `vibrant` · `expressive` · `content` · `rainbow` · `fruitSalad` | 2 | 0 | `tonalSpot` × 2 |
| [`FloatingLabelBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L499) | `never` · `auto` · `always` | 7 | 0 | `auto` × 1 |
| [`HourFormat`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time.dart#L255) | `HH` · `H` · `h` | 0 | 0 | — |
| [`IconAlignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L32) | `start` · `end` | 12 | 0 | — |
| [`ListTileControlAffinity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L59) | `leading` · `trailing` · `platform` | 11 | 0 | — |
| [`ListTileStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L46) | `list` · `drawer` | 5 | 0 | — |
| [`ListTileTitleAlignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L84) | `threeLine` · `titleHeight` · `top` · `center` · `bottom` | 8 | 0 | — |
| [`MaterialBannerClosedReason`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/banner.dart#L28) | `dismiss` · `swipe` · `hide` · `remove` | 2 | 0 | `hide` × 1 · `remove` × 1 |
| [`MaterialTapTargetSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L148) | `padded` · `shrinkWrap` | 50 | 0 | — |
| [`MaterialType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material.dart#L33) | `canvas` · `card` · `circle` · `button` · `transparency` | 1 | 0 | `canvas` × 1 |
| [`NavigationDestinationLabelBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_bar.dart#L339) | `alwaysShow` · `alwaysHide` · `onlyShowSelected` | 3 | 0 | — |
| [`NavigationRailLabelType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1077) | `none` · `selected` · `all` | 3 | 0 | — |
| [`PopupMenuPosition`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/popup_menu_theme.dart#L18) | `over` · `under` | 3 | 0 | — |
| [`RefreshIndicatorStatus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/refresh_indicator.dart#L43) | `drag` · `armed` · `snap` · `refresh` · `done` · `canceled` | 0 | 1 | — |
| [`RefreshIndicatorTriggerMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/refresh_indicator.dart#L64) | `anywhere` · `onEdge` | 3 | 0 | `onEdge` × 3 |
| [`ScriptCategory`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L20) | `englishLike` · `dense` · `tall` | 1 | 0 | — |
| [`ShowValueIndicator`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_theme.dart#L114) | `onlyForDiscrete` · `onlyForContinuous` · `always` `†` · `onDrag` · `alwaysVisible` · `never` | 4 | 0 | — |
| [`SliderInteraction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L45) | `tapAndSlide` · `tapOnly` · `slideOnly` · `slideThumb` | 4 | 0 | — |
| [`SnackBarBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/snack_bar_theme.dart#L24) | `fixed` · `floating` | 3 | 0 | — |
| [`SnackBarClosedReason`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/snack_bar.dart#L37) | `action` · `dismiss` · `swipe` · `hide` · `remove` · `timeout` | 2 | 0 | `hide` × 1 · `remove` × 1 |
| [`StepState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L26) | `indexed` · `editing` · `complete` · `disabled` · `error` | 1 | 1 | `indexed` × 1 |
| [`StepperType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L50) | `vertical` · `horizontal` | 1 | 0 | `vertical` × 1 |
| [`StretchMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/flexible_space_bar.dart#L32) | `zoomBackground` · `blurBackground` · `fadeTitle` | 0 | 1 | — |
| [`TabAlignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L55) | `start` · `startOffset` · `fill` · `center` | 6 | 0 | — |
| [`TabBarIndicatorSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L34) | `tab` · `label` | 6 | 0 | — |
| [`TabIndicatorAnimation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L90) | `linear` · `elastic` | 6 | 0 | — |
| [`ThemeMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L56) | `system` · `light` · `dark` | 2 | 0 | `system` × 2 |
| [`Thumb`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_theme.dart#L150) | `start` · `end` | 8 | 2 | — |
| [`TimeOfDayFormat`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time.dart#L203) | `HH_colon_mm` · `HH_dot_mm` · `frenchCanadian` · `H_colon_mm` · `h_colon_mm_space_a` · `a_space_h_colon_mm` | 1 | 0 | — |
| [`TimePickerEntryMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time_picker.dart#L53) | `dial` · `input` · `dialOnly` · `inputOnly` | 2 | 2 | `dial` × 2 |

## painting

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`Axis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart#L117) | `horizontal` · `vertical` | 59 | 0 | `horizontal` × 13 · `vertical` × 26 |
| [`AxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart#L180) | `up` · `right` · `down` · `left` | 43 | 0 | `down` × 9 |
| [`BorderStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L18) | `none` · `solid` | 7 | 0 | `solid` × 5 |
| [`BoxFit`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_fit.dart#L16) | `fill` · `contain` · `cover` · `fitWidth` · `fitHeight` · `none` · `scaleDown` | 22 | 0 | `contain` × 2 |
| [`BoxShape`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_border.dart#L20) | `rectangle` · `circle` | 11 | 0 | `rectangle` × 9 · `circle` × 1 |
| [`FlutterLogoStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/flutter_logo.dart#L24) | `markOnly` · `horizontal` · `stacked` | 2 | 0 | `markOnly` × 2 |
| [`ImageRepeat`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L28) | `repeat` · `repeatX` · `repeatY` · `noRepeat` | 13 | 0 | `noRepeat` × 13 |
| [`RenderComparison`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart#L79) | `identical` · `metadata` · `paint` · `layout` | 0 | 0 | — |
| [`ResizeImagePolicy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L835) | `exact` · `fit` | 1 | 0 | `exact` × 1 |
| [`TextOverflow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L44) | `clip` · `fade` · `ellipsis` · `visible` | 11 | 0 | `clip` × 5 |
| [`TextWidthBasis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L150) | `parent` · `longestLine` | 14 | 0 | `parent` × 9 |
| [`VerticalDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart#L157) | `up` · `down` | 13 | 0 | `down` × 8 |
| [`WebHtmlElementStrategy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1530) | `never` · `fallback` · `prefer` | 4 | 0 | `never` × 4 |

## physics

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`SpringType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L161) | `criticallyDamped` · `underDamped` · `overDamped` | 0 | 0 | — |

## rendering

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`CacheExtentStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L135) | `pixel` · `viewport` | 7 | 0 | `pixel` × 4 |
| [`ClipOverlapBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_clip.dart#L18) | `none` · `followEdge` · `preserveShape` | 4 | 0 | `followEdge` × 4 |
| [`CrossAxisAlignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L268) | `start` · `end` · `center` · `stretch` · `baseline` | 7 | 0 | `center` × 6 |
| [`DecorationPosition`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2375) | `background` · `foreground` | 5 | 0 | `background` × 5 |
| [`FlexFit`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L104) | `tight` · `loose` | 1 | 0 | `loose` × 1 |
| [`GrowthDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L95) | `forward` · `reverse` | 12 | 0 | — |
| [`HitTestBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L145) | `deferToChild` · `opaque` · `translucent` | 42 | 0 | `deferToChild` × 10 · `opaque` × 25 · `translucent` × 1 |
| [`MainAxisAlignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L189) | `start` · `end` · `center` · `spaceBetween` · `spaceAround` · `spaceEvenly` | 14 | 0 | `start` × 4 |
| [`MainAxisSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L148) | `min` · `max` | 7 | 0 | `max` × 4 |
| [`OverflowBoxFit`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L585) | `max` · `deferToChild` | 2 | 0 | `max` × 2 |
| [`PerformanceOverlayOption`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/performance_overlay.dart#L14) | `displayRasterizerStatistics` · `visualizeRasterizerStatistics` · `displayEngineStatistics` · `visualizeEngineStatistics` | 0 | 0 | — |
| [`PlatformViewHitTestBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L21) | `opaque` · `translucent` · `transparent` | 12 | 0 | `opaque` × 5 |
| [`RenderAnimatedSizeState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart#L13) | `start` · `stable` · `changed` · `unstable` | 0 | 0 | — |
| [`RenderingServiceExtensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/service_extensions.dart#L15) | `invertOversizedImages` · `debugPaint` · `debugPaintBaselinesEnabled` · `repaintRainbow` · `debugDumpLayerTree` · `debugDisableClipLayers` · `debugDisablePhysicalShapeLayers` · `debugDisableOpacityLayers` · `debugDumpRenderTree` · `debugDumpSemanticsTreeInTraversalOrder` · `debugDumpSemanticsTreeInInverseHitTestOrder` · `profileRenderObjectPaints` · `profileRenderObjectLayouts` | 0 | 0 | — |
| [`ScrollDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport_offset.dart#L15) | `idle` · `forward` · `reverse` | 10 | 0 | — |
| [`SelectionEventType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L374) | `startEdgeUpdate` · `endEdgeUpdate` · `clear` · `selectAll` · `selectWord` · `selectParagraph` · `granularlyExtendSelection` · `directionallyExtendSelection` | 0 | 0 | — |
| [`SelectionExtendDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L574) | `previousLine` · `nextLine` · `forward` · `backward` | 2 | 0 | — |
| [`SelectionResult`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L15) | `next` · `previous` · `end` · `pending` · `none` | 0 | 0 | — |
| [`SelectionStatus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L699) | `uncollapsed` · `collapsed` · `none` | 2 | 0 | — |
| [`SliverPaintOrder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L144) | `firstIsTop` · `lastIsTop` | 7 | 0 | `firstIsTop` × 7 |
| [`StackFit`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/stack.dart#L291) | `loose` · `expand` · `passthrough` | 4 | 0 | `loose` × 4 |
| [`TableCellVerticalAlignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L329) | `top` · `middle` · `bottom` · `baseline` · `fill` · `intrinsicHeight` | 3 | 0 | `top` × 2 |
| [`TextGranularity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L417) | `character` · `word` · `paragraph` · `line` · `document` | 3 | 0 | — |
| [`TextSelectionHandleType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L892) | `left` · `right` · `collapsed` | 15 | 0 | — |
| [`WrapAlignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/wrap.dart#L59) | `start` · `end` · `center` · `spaceBetween` · `spaceAround` · `spaceEvenly` | 4 | 0 | `start` × 4 |
| [`WrapCrossAlignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/wrap.dart#L130) | `start` · `end` · `center` | 2 | 0 | `start` × 2 |

## scheduler

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`SchedulerPhase`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L150) | `idle` · `transientCallbacks` · `midFrameMicrotasks` · `persistentCallbacks` · `postFrameCallbacks` | 0 | 0 | — |
| [`SchedulerServiceExtensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/service_extensions.dart#L8) | `timeDilation` | 0 | 0 | — |

## semantics

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`AccessibilityFocusBlockType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L119) | `none` · `blockSubtree` · `blockNode` | 3 | 0 | — |
| [`Assertiveness`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics_event.dart#L14) | `polite` · `assertive` | 3 | 0 | `polite` × 3 |
| [`DebugSemanticsDumpOrder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L7172) | `inverseHitTest` · `traversalOrder` | 5 | 0 | `traversalOrder` × 4 |

## services

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`ContentSensitivity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L12) | `autoSensitive` · `sensitive` · `notSensitive` | 4 | 0 | — |
| [`DeviceOrientation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/system_chrome.dart#L28) | `portraitUp` · `landscapeLeft` · `portraitDown` · `landscapeRight` | 0 | 1 | — |
| [`FloatingCursorDragState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L933) | `Start` · `Update` · `End` | 2 | 0 | — |
| [`KeyDataTransitMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L712) `†` | `rawKeyData` `†` · `keyDataThenRawKeyData` `†` | 0 | 0 | — |
| [`KeyboardLockMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L58) | `numLock` · `scrollLock` · `capsLock` | 0 | 0 | — |
| [`KeyboardSide`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard.dart#L28) `†` | `any` · `left` · `right` · `all` | 11 | 0 | `any` × 11 |
| [`MaxLengthEnforcement`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L22) | `none` · `enforced` · `truncateAfterCompositionEnds` | 5 | 0 | — |
| [`ModifierKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard.dart#L58) `†` | `controlModifier` · `shiftModifier` · `altModifier` · `metaModifier` · `capsLockModifier` · `numLockModifier` · `scrollLockModifier` · `functionModifier` · `symbolModifier` | 22 | 0 | — |
| [`SelectionChangedCause`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1216) | `tap` · `doubleTap` · `longPress` · `forcePress` · `keyboard` · `toolbar` · `drag` · `stylusHandwriting` | 30 | 3 | — |
| [`ServicesServiceExtensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/service_extensions.dart#L9) | `profilePlatformChannels` · `evict` | 0 | 0 | — |
| [`SmartDashesType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L49) | `disabled` · `enabled` | 12 | 0 | — |
| [`SmartQuotesType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L72) | `disabled` · `enabled` | 12 | 0 | — |
| [`SwipeEdge`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/predictive_back_event.dart#L9) | `left` · `right` | 0 | 0 | — |
| [`SystemSoundType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/system_sound.dart#L7) | `click` · `tick` · `alert` | 1 | 0 | — |
| [`SystemUiMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/system_chrome.dart#L97) | `leanBack` · `immersive` · `immersiveSticky` · `edgeToEdge` · `manual` | 1 | 0 | — |
| [`SystemUiOverlay`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/system_chrome.dart#L84) | `top` · `bottom` | 0 | 1 | — |
| [`TextCapitalization`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L484) | `words` · `sentences` · `characters` · `none` | 13 | 0 | `none` × 7 |
| [`TextInputAction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L297) | `none` · `unspecified` · `done` · `go` · `search` · `send` · `next` · `previous` · `continueAction` · `join` · `route` · `emergencyCall` · `newline` | 16 | 0 | `done` × 1 · `search` × 1 |
| [`UiKitViewGestureBlockingPolicy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1642) | `eager` · `waitUntilTouchesEnded` · `doNotBlockGesture` · `fallbackToPluginDefault` | 2 | 0 | `fallbackToPluginDefault` × 2 |
| [`UndoDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/undo_manager.dart#L9) | `undo` · `redo` | 2 | 0 | — |

## widgets

| 소유 타입 | 공개 이름 | 직접 | 중첩 | 기본값 |
| --- | --- | --- | --- | --- |
| [`AccessibilityEvaluationType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L23) `U` | `minimumTapTarget` · `labeledTapTarget` · `minimumTextContrast` · `minimumNonTextContrast` · `unlabeledLeafNode` · `title` | 0 | 0 | — |
| [`AccessibilityServiceExtensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/service_extensions.dart#L542) | `getSemanticsTree` · `getIssuesAndSemanticsTree` · `enableSemantics` · `disposeSemantics` | 0 | 0 | — |
| [`AndroidOverscrollIndicator`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L39) | `stretch` · `glow` | 0 | 0 | — |
| [`AutofillContextAction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autofill.dart#L16) | `commit` · `cancel` | 1 | 0 | `commit` × 1 |
| [`AutovalidateMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L942) | `disabled` · `always` · `onUserInteraction` · `onUnfocus` · `onUserInteractionIfError` | 6 | 0 | `disabled` × 2 |
| [`BannerLocation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/banner.dart#L32) | `topStart` · `topEnd` · `bottomStart` · `bottomEnd` | 2 | 0 | — |
| [`ChangeReportingBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L32) | `onScrollEnd` · `onScrollUpdate` | 6 | 0 | `onScrollUpdate` × 6 |
| [`ClipboardStatus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L3891) | `pasteable` · `unknown` · `notPasteable` | 4 | 7 | `unknown` × 1 |
| [`ConnectionState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L162) | `none` · `waiting` · `active` · `done` | 3 | 0 | — |
| [`ContextMenuButtonType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/context_menu_button_item.dart#L13) | `cut` · `copy` · `paste` · `selectAll` · `delete` · `lookUp` · `searchWeb` · `share` · `liveTextInput` · `custom` | 2 | 0 | — |
| [`CrossFadeState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_cross_fade.dart#L23) | `showFirst` · `showSecond` | 1 | 0 | — |
| [`DiagonalDragBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable.dart#L1796) | `none` · `weightedEvent` · `weightedContinuous` · `free` | 2 | 0 | `none` × 2 |
| [`DismissDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L41) | `vertical` · `horizontal` · `endToStart` · `startToEnd` · `up` · `down` · `none` | 5 | 3 | `horizontal` × 2 |
| [`FadeInImageTransition`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L15) | `sequential` · `fadeInOver` | 3 | 0 | `sequential` × 3 |
| [`FloatingHeaderSnapMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_floating_header.dart#L22) | `overlay` · `scroll` | 1 | 0 | — |
| [`FocusHighlightMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1549) | `touch` · `traditional` | 0 | 2 | — |
| [`FocusHighlightStrategy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1569) | `automatic` · `alwaysTouch` · `alwaysTraditional` | 0 | 0 | — |
| [`HeroFlightDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/heroes.dart#L56) | `push` · `pop` | 0 | 1 | — |
| [`InspectorButtonVariant`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L3146) | `filled` · `toggle` · `iconOnly` | 1 | 0 | — |
| [`KeyEventResult`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L71) | `handled` · `ignored` · `skipRemainingHandlers` | 0 | 15 | — |
| [`LiveTextInputStatus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L3999) | `enabled` · `unknown` · `disabled` | 1 | 0 | `unknown` × 1 |
| [`LockState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L150) | `ignored` · `locked` · `unlocked` | 1 | 0 | `ignored` × 1 |
| [`NavigationMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2357) | `traditional` · `directional` | 2 | 0 | `traditional` × 1 |
| [`OptionsViewOpenDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L91) | `up` · `down` · `mostSpace` | 2 | 0 | `down` × 2 |
| [`Orientation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L33) | `portrait` · `landscape` | 2 | 2 | — |
| [`OverflowBarAlignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overflow_bar.dart#L15) | `start` · `end` · `center` | 4 | 0 | `start` × 1 · `end` × 1 |
| [`OverlayChildLocation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L1783) | `nearestOverlay` · `rootOverlay` | 2 | 0 | `nearestOverlay` × 2 |
| [`PanAxis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L1303) | `horizontal` · `vertical` · `aligned` · `free` | 2 | 0 | `free` × 2 |
| [`PlatformProvidedMenuItemType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L943) | `about` · `quit` · `servicesSubmenu` · `hide` · `hideOtherApplications` · `showAllApplications` · `startSpeaking` · `stopSpeaking` · `toggleFullScreen` · `minimizeWindow` · `zoomWindow` · `arrangeWindowsInFront` | 2 | 0 | — |
| [`RepeatMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/repeating_animation_builder.dart#L15) | `restart` · `reverse` | 1 | 0 | `restart` × 1 |
| [`RouteInformationReportingType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L583) | `none` · `neglect` · `navigate` | 2 | 0 | `none` × 2 |
| [`RoutePopDisposition`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L111) | `pop` · `doNotPop` · `bubble` | 0 | 0 | — |
| [`ScrollDecelerationRate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_physics.dart#L32) | `normal` · `fast` | 2 | 0 | `normal` × 2 |
| [`ScrollIncrementType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable_helpers.dart#L329) | `line` · `page` | 2 | 0 | `line` × 1 |
| [`ScrollPositionAlignmentPolicy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L36) | `explicit` · `keepVisibleAtEnd` · `keepVisibleAtStart` | 3 | 5 | `explicit` × 2 |
| [`ScrollViewKeyboardDismissBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L38) | `manual` · `onDrag` | 18 | 0 | — |
| [`ScrollbarOrientation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L47) | `left` · `right` · `top` · `bottom` | 4 | 0 | — |
| [`SelectableRegionSelectionStatus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3452) | `changing` · `finalized` | 0 | 0 | — |
| [`SnapshotMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/snapshot_widget.dart#L18) | `permissive` · `normal` · `forced` | 1 | 0 | `normal` × 1 |
| [`StandardComponentType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/standard_component_type.dart#L10) | `backButton` · `closeButton` · `moreButton` · `drawerButton` | 0 | 0 | — |
| [`TooltipTriggerMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_tooltip.dart#L119) | `manual` · `longPress` · `tap` | 4 | 0 | `longPress` × 1 |
| [`TraversalDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L71) | `up` · `right` · `down` · `left` | 6 | 0 | — |
| [`TraversalEdgeBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L96) | `closedLoop` · `leaveFlutterView` · `parentScope` · `stop` | 17 | 0 | `closedLoop` × 1 · `parentScope` × 1 · `stop` × 2 |
| [`UnfocusDisposition`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L283) | `scope` · `previouslyFocusedChild` | 1 | 0 | `scope` × 1 |
| [`WidgetInspectorServiceExtensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/service_extensions.dart#L128) | `structuredErrors` · `show` · `trackRebuildDirtyWidgets` · `widgetLocationIdMap` · `trackRepaintWidgets` · `disposeAllGroups` · `disposeGroup` · `isWidgetTreeReady` · `disposeId` · `setPubRootDirectories` `†` · `addPubRootDirectories` · `removePubRootDirectories` · `getPubRootDirectories` · `setSelectionById` · `getParentChain` · `getProperties` · `getChildren` · `getChildrenSummaryTree` · `getChildrenDetailsSubtree` · `getRootWidget` · `getRootWidgetTree` · `getRootWidgetSummaryTree` · `getRootWidgetSummaryTreeWithPreviews` · `getDetailsSubtree` · `getSelectedWidget` · `getSelectedSummaryWidget` · `isWidgetCreationTracked` · `screenshot` · `getLayoutExplorerNode` · `setFlexFit` · `setFlexFactor` · `setFlexProperties` | 0 | 0 | — |
| [`WidgetState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L138) | `hovered` · `focused` · `pressed` · `dragged` · `selected` · `scrolledUnder` · `disabled` · `error` | 5 | 35 | — |
| [`WidgetsServiceExtensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/service_extensions.dart#L17) | `debugDumpApp` · `debugDumpFocusTree` · `showPerformanceOverlay` · `didSendFirstFrameEvent` · `didSendFirstFrameRasterizedEvent` · `fastReassemble` · `profileWidgetBuilds` · `profileUserWidgetBuilds` · `debugAllowBanner` · `accessibilityEvaluations` | 0 | 0 | — |
| [`WindowDragEdge`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L278) `U` | `northWest` · `north` · `northEast` · `west` · `east` · `southWest` · `south` · `southEast` | 1 | 0 | — |
| [`WindowPositionerAnchor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_positioner.dart#L11) `U` | `center` · `top` · `bottom` · `left` · `right` · `topLeft` · `bottomLeft` · `topRight` · `bottomRight` | 4 | 0 | `center` × 2 |
