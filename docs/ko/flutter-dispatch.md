[English](../en/flutter-dispatch.md) | [简体中文](../zh-CN/flutter-dispatch.md) | 한국어

# Flutter 재정의와 수신자 검사

[구체 조회와 재정의 매개변수 대조](flutter-implementations.md).

[프레임워크 집계](flutter-consumers.md) · [미확정 용례](flutter-use-gaps.md) · [독립 검사](flutter-use-scenarios.md)

[`Text.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L722)는 프레임워크 대조에서 유입 참조가 직접 잡히지 않는다. [요소](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5907)는 [`StatelessWidget.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L535)를 호출한다. 분석기는 그 수신자 타입에 `Text`를 허용한다. 실제 호출을 확정하려면 선택 프레임에서 해당 요소가 그 위젯으로 구성됨을 추가로 보여야 한다.

## 상속 계약 확인

1. 각 인터페이스의 `interfaceMembers`에서 로컬 선언을 검사한다. 분석기 이름으로 [`getOverridden`](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement/getOverridden.html)을 조회한다. 메서드, 게터와 세터를 분리한다. 합성 접근자는 원래 필드에 연결하고 읽기·쓰기 방향을 보존한다. 소유자와 추상 여부도 유지한다.
2. 결과 10,142개 중 962개는 조사 루트 밖에서 끝난다. 나머지 9,180개는 출발 선언, 대상과 방향 기준 9,115쌍이다. 같은 방향으로 연결을 따라가며 순환을 제외한다. 상위 선언이 단언에서만 언급되면 본문 근거가 없다.
3. 게터와 필드는 상위 게터나 필드의 쓰기 외 본문 용례가 필요하다. 세터는 대응 방향의 쓰기가 필요하다. 메서드는 연산자와 메서드 참조를 포함한 모든 `B` 연산을 본다. 표에서는 선언당 한 번 센다.

| 방향 | 원본 | 쌍 | 기존 수집기의 로컬 선언을 출발점으로 한 쌍 |
| --- | --- | --- | --- |
| `METHOD` | 7431 | 6708 | 3594 |
| `GETTER` | 2695 | 2393 | 960 |
| `SETTER` | 16 | 14 | 9 |

원래 선언에서 한 단계 떨어진 곳에 근거가 있으면 `direct`, 더 멀리에서만 찾으면 `indirect`, 범위 안 상위 선언에 근거가 없으면 `no-hit`, 선택 방향에 색인된 상위 선언이 없으면 `none`이다. 자체 본문 참조와 독립된 표지다. 아래 표는 `B`를 우선하고 나머지 열은 `B`가 없는 선언만 나눈다. 필드 행에는 열거형 값이, 게터·세터 행에는 라이브러리 선언이 포함된다.

| 그룹 | 선언 | B | `direct` | `indirect` | `no-hit` | `none` |
| --- | --- | --- | --- | --- | --- | --- |
| `METHOD` | 7101 | 3142 | 2777 | 154 | 160 | 868 |
| `GETTER` | 3009 | 1797 | 451 | 11 | 38 | 712 |
| `SETTER` | 573 | 509 | 6 | 0 | 0 | 58 |
| `FIELD` | 19406 | 8858 | 25 | 2 | 0 | 10521 |
| Σ | 30089 | 14306 | 3259 | 167 | 198 | 12159 |

`B`가 없는 선언 중 3,426개에 상위 근거가 있다. 최단 경로는 한 단계 3,259개, 두 단계 154개, 세 단계 13개다. 이 중 17개는 추상 메서드다. 상위 메서드만 호출하는 경우도 포함될 수 있다. 이 단계의 이름 일치는 실행 판정이 아니다.

## 위치별 수신자 검사

상위 대상 1,039개와 서로 다른 사용 기록 6,417개를 후보 선언과 조합한다. 조합 110,963개에 아래 검사를 순서대로 적용한다. [`isSubtypeOf`](https://pub.dev/documentation/analyzer/latest/dart_element_type_system/TypeSystem/isSubtypeOf.html)가 참인 쌍만 `fits`로 둔다. 분석기는 후보 소유자의 [`thisType`](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement/thisType.html)과 명시적 수신자의 정적 타입을 비교한다. 참이어도 인스턴스 생성, 분기, 실제 런타임 타입이나 메서드 참조의 호출 여부는 남는다.

메서드·속성의 실제 수신자, 식별자 접두사, 연산자의 왼쪽 또는 단항 피연산자를 쓴다. 대입은 인덱스 접근을 포함해 왼쪽 대상을 검사한다. 명시적 `super`는 가상 호출 후보에서 뺀다. 이 검사에서 닫힌 타입은 인자도 재귀적으로 닫힌 분석기 `InterfaceType`이다. 다른 타입은 미확정으로 둔다. 음성 결과는 그 위치의 검사 대상 소유자 타입을 배제한다. 다른 인터페이스를 추가한 앱 하위 타입은 다시 검사한다.

| ID | 검사 | METHOD | GETTER | SETTER | FIELD | Σ |
| --- | --- | --- | --- | --- | --- | --- |
| `super` | 명시적 상위 접근 | 97763 | 65 | 18 | 0 | 97846 |
| `implicitOrOther` | 이 규칙으로 명시적 수신자 미확인 | 1447 | 440 | 0 | 33 | 1920 |
| `abstractOrMixin` | 비봉인 구체 클래스나 열거형 밖의 소유자 | 1884 | 102 | 0 | 1 | 1987 |
| `genericOwner` | 소유자 타입 미확정 | 906 | 521 | 0 | 12 | 1439 |
| `unknownReceiver` | 수신자 타입 없음 또는 미확정 | 246 | 20 | 12 | 0 | 278 |
| `fits` | 하위 타입 검사 참 | 5360 | 1504 | 18 | 46 | 6928 |
| `different` | 하위 타입 검사 거짓 | 307 | 109 | 147 | 2 | 565 |

선언별로 일치가 하나라도 있으면 먼저 세고, 없으면 미확정 쌍이 남은 경우를 센다. 마지막 그룹은 명시적 상위 접근만 있다. 불일치만 있거나 상위 접근과 불일치만 있는 선언은 없었다.

| 그룹 | Σ | `fits` | 미확정 | `super` |
| --- | --- | --- | --- | --- |
| `METHOD` | 2931 | 1927 | 970 | 34 |
| `GETTER` | 462 | 363 | 96 | 3 |
| `SETTER` | 6 | 4 | 2 | 0 |
| `FIELD` | 27 | 9 | 18 | 0 |
| Σ | 3426 | 2303 | 1086 | 37 |

## 메서드별 주요 검사

| 이름 | Σ | `fits` | 미확정 | `super` |
| --- | --- | --- | --- | --- |
| `createState` | 217 | 183 | 34 | 0 |
| `build` | 183 | 169 | 14 | 0 |
| `performLayout` | 51 | 0 | 51 | 0 |
| `paint` | 91 | 35 | 56 | 0 |
| `describeSemanticsConfiguration` | 17 | 13 | 4 | 0 |
| `handleEvent` | 14 | 6 | 8 | 0 |
| `didUpdateWidget` | 17 | 13 | 4 | 0 |
| `dispose` | 57 | 44 | 12 | 1 |
| `debugFillProperties` | 373 | 358 | 15 | 0 |

앞 모집단에서 고른 이름이다. 아래에는 대표 경로와 해당 상위 위치의 접근 분류를 연결했다. 상태 변화를 확인하기 전에 정확한 세터 방향을 포함해 결정된 대상과 수신자를 따른다.

| 후보 | 상위 | 참조 위치 | 접근 | 결과 |
| --- | --- | --- | --- | --- |
| [`widgets.Text.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L722) | [`widgets.StatelessWidget.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L535) | [`widgets.StatelessElement.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5907) | `invoke` | `fits` |
| [`material.Checkbox.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox.dart#L409) | [`widgets.StatefulWidget.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L783) | [`widgets.StatefulElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5920) | `invoke` | `fits` |
| [`widgets.Padding.updateRenderObject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2343) | [`widgets.RenderObjectWidget.updateRenderObject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1921) | [`widgets.RenderObjectElement._performRebuild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6861) | `invoke` | `fits` |
| [`dart:ui.ImageShader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5384) | [`dart:ui.Shader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4854) | [`dart:ui.ImageShader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5386) | `invoke` | `super` |
| [`cupertino.CupertinoPageRoute.title`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L328) | [`cupertino.CupertinoRouteTransitionMixin.title`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L100) | [`cupertino._NavigationBarStaticComponents._derivedTitle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L1979) | `read` | `genericOwner` |
| [`material.MaterialPointArcTween.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart#L161) | [`animation.Tween.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L285) | [`cupertino._CupertinoButtonState._setTween`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L360) | `write` | `different` |
| [`widgets.PageRouteBuilder.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L143) | [`widgets.ModalRoute.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L1765) | [`widgets.ModalRoute.buildModalBarrier`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2300) | `read` | `implicitOrOther` |
| [`rendering.RenderAnimatedSize.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart#L244) | [`rendering.RenderObject.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2996) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `invoke` | `implicitOrOther` |
| [`material.UnderlineInputBorder.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_border.dart#L235) | [`material.InputBorder.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_border.dart#L65) | [`material._InputBorderPainter.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L155) | `invoke` | `fits` |
| [`rendering.RenderCustomPaint.describeSemanticsConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L663) | [`rendering.RenderObject.describeSemanticsConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3818) | [`rendering._SemanticsConfigurationProvider.original`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L5396) | `invoke` | `fits` |
| [`painting.TextSpan.handleEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_span.dart#L271) | [`gestures.HitTestTarget.handleEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/hit_test.dart#L45) | [`gestures.GestureBinding.dispatchEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L508) | `invoke` | `fits` |

[투명도 트윈](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L324)은 `Tween<double>`이다. [끝값 쓰기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L360)에서 이 수신자로 [`Tween<Offset>` 구현](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart#L34)을 선택할 수 없다. [`ImageShader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5386)는 상위를 명시적으로 호출한다. 다른 위치에 호환 수신자가 있어도 거부한 쌍을 후속 검사에 남긴다.
## 수신자 생략 호출 재검사

첫 검사에서는 배치 재정의 51개가 모두 미확정이다. [배치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2929)와 [크기 변경 없는 배치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777)는 수신자를 생략해 호출한다. 소유 인터페이스가 확인되고 정적이 아닌 메서드에 연결된 수신자 생략 호출 중 캐스케이드를 제외해 [`this`](https://dart.dev/language/classes)를 검사한다. [명시 대상](https://pub.dev/documentation/analyzer/latest/dart_ast_ast/MethodInvocation-class.html)이 없어야 한다. 닫힌 타입과 소유자 검사는 유지한다. 다른 암묵 접근은 미확정으로 둔다.

수신자 미해결 쌍 1,920개 중 선언 679개에 걸친 위치 477곳의 1,287쌍을 다시 검사한다. 618쌍은 일치하고 249쌍은 소유자 타입이 맞지 않는다. 209쌍은 추상 또는 믹스인 소유자, 66쌍은 닫히지 않은 소유자 타입, 145쌍은 그 밖의 수신자 타입으로 남는다. 명시적 검사 결과는 유지됐다.

| 그룹 | Σ | 명시 일치 | 추가 암묵 일치 | 미확정 | 불일치 있음 | `super` |
| --- | --- | --- | --- | --- | --- | --- |
| `createState` | 217 | 183 | 0 | 34 | 0 | 0 |
| `build` | 183 | 169 | 2 | 12 | 0 | 0 |
| `performLayout` | 51 | 0 | 46 | 5 | 0 | 0 |
| `paint` | 91 | 35 | 47 | 9 | 0 | 0 |
| `describeSemanticsConfiguration` | 17 | 13 | 0 | 4 | 0 | 0 |
| `handleEvent` | 14 | 6 | 0 | 8 | 0 | 0 |
| `didUpdateWidget` | 17 | 13 | 0 | 4 | 0 | 0 |
| `dispose` | 57 | 44 | 1 | 11 | 0 | 1 |
| `debugFillProperties` | 373 | 358 | 0 | 15 | 0 | 0 |
| 모든 이름 | 3426 | 2303 | 315 | 767 | 4 | 37 |

마지막 두 열에는 일치나 미해결 위치가 없다. 한쪽은 타입 불일치가 하나 이상이고 다른 쪽은 명시 상위 호출뿐이다. 새 배치 일치에는 [`RenderAnimatedSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart#L245)가 포함된다. 다음 배치 소유자와 수신자 음성 사례를 재검사용으로 보존한다.

| 그룹 | 후보 | 예시 위치 | 수신자 |
| --- | --- | --- | --- |
| `different` | [`cupertino.CupertinoDynamicColor.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L1090) | [`foundation.DiagnosticableTree.toStringShallow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3380) | `DiagnosticableTree` |
| `different` | [`foundation.FlutterErrorDetails.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L735) | [`foundation.DiagnosticableTree.toStringShallow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3380) | `DiagnosticableTree` |
| `open` | [`rendering.RenderBox.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L2880) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `open` | [`rendering.RenderSliverScrollingPersistentHeader.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L385) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `open` | [`rendering.RenderSliverPinnedPersistentHeader.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L419) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `open` | [`rendering.RenderSliverFloatingPersistentHeader.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L649) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `different` | [`widgets.FixedExtentMetrics.copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L344) | [`widgets.ScrollPosition._isMetricsChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L632) | `ScrollPosition` |
| `different` | [`widgets.PageMetrics.copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L301) | [`widgets.ScrollPosition._isMetricsChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L632) | `ScrollPosition` |
| `open` | [`widgets.RenderTwoDimensionalViewport.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L1324) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
