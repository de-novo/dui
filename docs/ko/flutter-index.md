[English](../en/flutter-index.md) | [简体中文](../zh-CN/flutter-index.md) | 한국어

# Flutter API 색인 대조

[소유자별 내보내기, 읽기, 쓰기와 상속 메서드 조회](flutter-access-paths.md)

[선언 스냅샷](flutter-declarations.md), [DUI 기준](https://github.com/de-novo/dui/tree/b5051446b8247014b84a1c2dc8966b543a77f2dd), 독립된 [API 색인](https://api.flutter.dev/flutter/index.json)을 사용한다. 2026-12-28 (KST)에 받은 색인은 92,965개이고 SHA-256은 `ce831bac47dbd3719dc3691ebdb4daa7b38ca2fe72f32193718a47a4f61b3c6b`다. 가변 자료로 정확한 빌드 리비전은 미확인이다. 로컬 해시로 변경 여부를 판단하고 시그니처는 고정 SDK를 따른다.

## 조회 재현

1. `qualifiedName` 첫 구간이 아래 14개 이름 공간 중 하나인 경우만 포함한다. 라이브러리 링크도 유지한다. 앞선 점 구분 접두어 제외 방식은 후보 5,080건에 범위 밖 라이브러리 제목 하나를 남겼다. 정정한 수는 5,079건이다.
2. 각 루트를 SDK 라이브러리에 연결하고 첫 식별자를 분석기의 공개 이름 공간에서 찾는다. 인스턴스는 상속 멤버가 포함된 인터페이스에서 읽기와 쓰기를 나눠 찾는다. 정적 멤버는 지정한 소유자만 본다. [생성자](https://dart.dev/language/constructors)는 반복된 소유자 이름을 빼고 `new` 또는 명명된 생성자를 찾는다. 암시적 생성자와 주 생성자를 보존한다.
3. 문서 종류를 유지한다. 연산자는 `operator ` 접두어를 빼고 `unary-`와 `[]=`를 보존한다. 단항 음수 13개가 뺄셈과 충돌할 수 있다. 선언 소유자, 소스 위치와 인자 수로 구별한다. 공개 수신자가 멤버를 드러내면 비공개 원본도 보존한다.
4. 속성은 읽기 선언을 우선하고 없으면 쓰기를 택한다. 별도 쓰기 대상도 남긴다. 합성 접근자는 필드로, 제네릭 멤버는 원래 선언으로 연결한다. 치환 후 타입을 보존한다.

| 루트 | 색인 | 인자 외 동명 | 인자만 동명 | 동명 없음 |
| --- | --- | --- | --- | --- |
| `animation` | 377 | 302 | 0 | 75 |
| `cupertino` | 2591 | 2388 | 0 | 203 |
| `dart:ui` | 1384 | 1047 | 8 | 329 |
| `foundation` | 589 | 492 | 2 | 95 |
| `gestures` | 892 | 720 | 0 | 172 |
| `material` | 14897 | 14172 | 2 | 723 |
| `painting` | 1329 | 1005 | 0 | 324 |
| `physics` | 70 | 56 | 0 | 14 |
| `rendering` | 3576 | 2316 | 26 | 1234 |
| `scheduler` | 116 | 89 | 0 | 27 |
| `semantics` | 475 | 424 | 0 | 51 |
| `services` | 2210 | 1971 | 0 | 239 |
| `widget_previews` | 46 | 39 | 0 | 7 |
| `widgets` | 7415 | 5775 | 54 | 1586 |
| Σ | 35967 | 30796 | 92 | 5079 |

라이브러리 페이지 14개와 심볼 35,953개가 남는다. 모든 심볼의 소유자가 이 이름 공간의 분석기 결과에 있다. 인자만 동명인 92개는 모두 비공개 상위 타입에서 찾았다. 색인은 상속 경로 대부분을 생략하므로 포함 여부만으로 가용성을 판단할 수 없다.

## 차이 5,079건의 판정

| 해석 | 행 |
| --- | --- |
| 소유자 이름이 반복된 명시 생성자 | 2063 |
| 암시적 생성자 | 168 |
| 확장 타입 주 생성자 | 1 |
| 기호로 선언한 로컬 연산자 | 332 |
| 공개 SDK 소유자에서 상속 | 1743 |
| 비공개 SDK 소유자에서 상속 | 270 |
| `dart:core` | 261 |
| `listen` | 5 |
| 생성된 열거형 `values` | 221 |
| 확장 타입 표현 필드 | 1 |
| 라이브러리 제목 | 14 |

[BaselineOffset](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985) 두 항목은 `new`와 `offset`이다. 암시적 생성자 링크 168개 중 구체 클래스는 98개, 추상 클래스는 70개다. 직접 생성, 상속과 팩토리는 [언어 규칙](https://dart.dev/language/class-modifiers)을 따른다.

[워크스페이스 잠금](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L673)은 `listen` 1.0.1을 고정한다. 동명이 없던 5개 경로는 [SelectionRegistrant](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L260)와 [PopNavigatorRouterDelegateMixin](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1606)의 `addListener`, `removeListener`와 `SelectionRegistrant.value`다. 추가 읽기인 `TextEditingController.value`는 동명 쓰기와 이미 일치했다. 그 밖의 외부 읽기는 [dart:core](https://api.dart.dev/dart-core/Object-class.html)에서 온다.

연산자 395개는 로컬 332개, 공개 상속 4개, 비공개 상속 2개, 코어 57개다. 상수로 계산되더라도 연산자 입력과 반환 타입을 남긴다.

## 읽기와 쓰기의 소유자가 다른 경우


속성 항목 10,504개 중 읽기 가능 10,500개, 양쪽 접근자 보유 878개, 쓰기 전용 4개다. 쌍 중 785개는 로컬, 80개는 같은 상속 소유자, 13개는 아래처럼 나뉜다. 별도 상수 항목 11,875개는 정적 읽기다.

| 수신자 | 읽기 | 쓰기 |
| --- | --- | --- |
| `material.MaterialPointArcTween.begin` | `Tween.begin` | `MaterialPointArcTween.begin` |
| `material.MaterialPointArcTween.end` | `Tween.end` | `MaterialPointArcTween.end` |
| `material.MaterialRectArcTween.begin` | `Tween.begin` | `MaterialRectArcTween.begin` |
| `material.MaterialRectArcTween.end` | `Tween.end` | `MaterialRectArcTween.end` |
| `material.MaterialRectCenterArcTween.begin` | `Tween.begin` | `MaterialRectCenterArcTween.begin` |
| `material.MaterialRectCenterArcTween.end` | `Tween.end` | `MaterialRectCenterArcTween.end` |
| `rendering.RenderBackdropFilter.layer` | `RenderBackdropFilter.layer` | `RenderObject.layer` |
| `rendering.RenderFollowerLayer.layer` | `RenderFollowerLayer.layer` | `RenderObject.layer` |
| `rendering.RenderShaderMask.layer` | `RenderShaderMask.layer` | `RenderObject.layer` |
| `widgets.FocusScopeNode.descendantsAreFocusable` | `FocusScopeNode.descendantsAreFocusable` | `FocusNode.descendantsAreFocusable` |
| `widgets.RestorableEnum.value` | `RestorableValue.value` | `RestorableEnum.value` |
| `widgets.RestorableEnumN.value` | `RestorableValue.value` | `RestorableEnumN.value` |
| `widgets.TextEditingController.value` | `ValueNotifier.value` | `TextEditingController.value` |

쓰기 전용

`rendering.PlatformViewRenderBox.hitTestBehavior`, `rendering.RenderTransform.transform`, `services.ServicesBinding.systemContextMenuClient`, `widgets.WidgetInspectorService.isSelectMode`

[TextEditingController](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L300)는 전달 전에 디버그에서 조합 범위를 검사한다. 선택, 조합, 알림과 리스너 재진입을 따로 시험한다. [Tween](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L267)의 끝점은 [하위 클래스 쓰기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart#L154)로 바꿀 수 있다. [RestorableEnum](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L615)도 쓰기를 특수화한다. 쓰기와 동명이어도 현재값의 근거는 없다.

## SDK에서 출발한 대조


이 방향은 원본 식별자로 센다. 47,664건 중 매개변수 12,398건은 [호출 분석](flutter-values.md)에 둔다. 남은 식별자 35,266개에 색인 심볼을 연결한다. 멤버 페이지는 양쪽 접근자를, 라이브러리 속성은 선택된 최상위 공개 대상을 유지한다. 같은 필드에서 생긴 접근자는 한 번 센다. 합성·외부·상속 이름이 새 원본 식별자를 만들지는 않는다.

| 건수 | 판정 |
| --- | --- |
| 33,732 | 색인 링크가 하나 이상이다. 재사용 전에 멤버 식별자와 방향을 대조한다. |
| 636 | 선택한 공개 이름 공간 밖이다. 모바일 범위 밖 80건을 포함한다. 나머지 556건은 출처 추적과 가용성 재검토를 위해 보존한다. |
| 887 | 소유자 페이지에서 확인한 공개 열거값이다. 아래에 정리했다. |
| 2 | [CheckedState](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1084)와 [Tristate](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1122)의 열거형 생성자다. 입력으로는 유한한 값 집합을 사용한다. |
| 5 | [PositionedGestureDetails](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/gesture_details.dart#L19), [DragGestureRecognizer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L81), [BaseTapAndDragGestureRecognizer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L750), [IOSSystemContextMenuItemData](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3162), [IOSSystemContextMenuItem](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L244)의 생성자다. 추상 인터페이스 하나와 봉인 클래스 넷으로 이 생성자를 직접 호출해 인스턴스를 만들 수 없다. |
| 2 | [debugDefaultTargetPlatformOverride](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart#L106)와 [timeDilation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L45)은 최상위 읽기·쓰기 이름이 같다. 쓰기 접미사를 포함한 공개 키로 연결한다. |
| 2 | [WidgetsBinding.windowingOwner](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1785)의 읽기와 [쓰기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1811)에 `@internal`이 붙는다. 창 관리 조건을 남기고 사용을 제한한다. |

두 번째 집계에서는 공개 SDK 타입 소유자 2,268개를 가져오기 경로 중복 없이 한 번씩 쓴다. 적용 가능성을 검사하기 전 공개 분석기 항목을 소유자, 범위, 접근 종류, 이름으로 세면 72,631개다. 의존 패키지와 코어 소유자의 788개는 별도다. 추상·보호·합성 항목 또는 앱이 사용할 수 없는 항목일 수 있다.

| 범위 | 분석기 | 색인 연결 | 색인 밖 |
| --- | --- | --- | --- |
| 생성자 | 2505 | 2232 | 273 |
| 정적 | 13563 | 12676 | 887 |
| 로컬 인스턴스 | 16518 | 16516 | 2 |
| 상속 인스턴스 | 40045 | 2464 | 37581 |
| Σ | 72631 | 33888 | 38743 |

색인 밖 생성자 273개는 위의 명시 선언 7개와 열거형 218개 및 추상 클래스 48개의 암시적 항목 266개다. 색인 밖 상속 항목 37,581개는 메서드 23,561개, 읽기 13,011개, 쓰기 1,009개다. 같은 선언을 구현하거나 상속하면 색인에서 보이는 것보다 접근 경로가 많아질 수 있다.

## 열거형 페이지와 적용 조건

색인의 열거형 소유자 221개에서 연결된 API 페이지의 값 앵커를 순서대로 읽었다. 이름 888개 중 887개는 소스 순서와 일치한 공개 값이고 하나는 비공개 표지다. 수집본 대조는 한정 이름과 HTML의 소문자 SHA-256 쌍을 이름순으로 정렬하고, 공백과 끝 줄바꿈 없는 JSON 중첩 배열을 UTF-8로 인코딩해 해시한다. 수집본 해시는 `9dc9845ff12f2676cf4dc88aa4aa3607a075cd76971fff5ac59a6d237c4a640f`다.

[ContentSensitivity](https://api.flutter.dev/flutter/services/ContentSensitivity.html)에는 `autoSensitive`, `sensitive`, `notSensitive`, `_unknown`이 보인다. [선언](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L37)의 마지막 이름은 비공개다. `values` 내 위치를 유지한다. 플랫폼 호출 전에 [isSupported](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L134)를 확인한다. [읽기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L106)는 이 표지에 `UnsupportedError`를 던진다. 채널 결과 null과 범위 밖 인덱스는 별도 경계로 둔다.

공개 표기의 열거값 910개 중 나머지 23개는 선택한 공개 이름 공간 밖의 소유자 3개에 있다. [AccessibilityEvaluationType](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L37), [WindowDragEdge](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L282), [WindowPositionerAnchor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_positioner.dart#L23)를 조건부 소스 근거로 남긴다.

## 수신자 회귀 검사

[수신자 경로 3,740개](flutter-declarations.md)를 색인에 연결하고 분석기 대상 위치를 대조했다. 인스턴스 읽기 3,727개, 정적 읽기 8개와 쓰기 전용 멤버 1개를 포함한 3,736개가 표기와 대상이 일치한다. 나머지 4개는 `CircularProgressIndicator`, `LinearProgressIndicator`의 `color`와 `valueColor`다. 두 타입 모두 [같은 두 필드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L100)를 상속한다. 경로 4개와 원본 식별자 2개를 확인한다. 선택 상태별 실제 우선값은 다시 검사한다. 이 조회로 앱 실행, 변환이나 픽셀 결과를 입증할 수 없다.
