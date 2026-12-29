[English](../en/flutter-callables.md) | [简体中文](../zh-CN/flutter-callables.md) | 한국어

# Flutter 콜백 인수와 결과

[시그니처 색인](flutter-signatures.md) · [결과 사례](flutter-callback-scenarios.md) · [인수 흐름](flutter-values.md) · [생성자 검사](flutter-checks.md) · [전이](flutter-transitions.md)

[선언 기준](flutter-declarations.md)은 Flutter 3.50.4, Dart 3.14.4, analyzer 14.8.0이다. 기록된 인수 23,623곳의 해석 요소와 선언을 대응한 뒤 함수 인수, 반환 타입, 레코드 필드와 타입 인수로 내려간다. 요소와 별칭 식별자, 제네릭 바인딩, 널 허용과 명명 여부를 보존한다. 이 순회에서 무효 타입이나 깊이 한도로 잘린 타입은 없었다. SDK 해석 한계는 유지된다.

## 인수의 직접 타입

| 분석기 분류 | 생성자 | 그 밖의 기록 위치 | 합계 |
| --- | --- | --- | --- |
| `class` | 10551 | 9468 | 20019 |
| `enum` | 1192 | 636 | 1828 |
| `callback` | 1149 | 384 | 1533 |
| `generic` | 68 | 151 | 219 |
| `dynamic` | 7 | 15 | 22 |
| `record` | 1 | 0 | 1 |
| `void` | 0 | 1 | 1 |
| Σ | 12,968 | 10,655 | 23,623 |

라이브러리 세터 둘은 여기에 두 위치를 더하며 직접 콜백은 없다. 멤버 세터는 스냅샷에 이 인수 목록이 없어 입력 571개를 별도로 검토한다. [`RawFloatingCursorPoint.startLocation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L992)의 레코드는 오프셋과 텍스트 위치 순서 및 바깥의 널 허용을 보존한다. [`void` 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/popup_menu.dart#L162)은 구분선의 일치 여부 검사다. 둘 다 콜백이 아니다.

클래스 위치 다섯 곳은 [`Function`](https://api.dart.dev/dart-core/Function-class.html) 또는 `Function?`이다. `PluginUtilities.getCallbackHandle`과 `SynchronousFuture` 및 `TickerFuture`의 `catchError`와 `then` 오류 처리기다. 선언만으로는 구체적인 호출 형식이 열려 있다. `call` 메서드를 가진 사용자 객체도 별도 멤버 해석과 호출 근거가 필요하다.

## 필수 여부, 널 허용과 명명

| 범위 | 위치 | 필수 | 널 허용 | 둘 다 | 별칭 사용 | 표시 | 별칭명 | 별칭 ID | 선언 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 생성자 | 1149 | 218 | 956 | 78 | 1127 | 239 | 223 | 224 | 452 |
| 메서드 | 350 | 287 | 85 | 23 | 321 | 97 | 73 | 73 | 319 |
| 최상위 함수 | 34 | 15 | 18 | 0 | 31 | 22 | 18 | 18 | 25 |
| 기록 입력 | 1533 | 520 | 1059 | 101 | 1479 | 321 | 276 | 278 | 796 |
| 멤버 세터 별도 | 69 | 69 | 65 | 65 | 69 | 21 | 23 | 23 | 69 |

[필수 여부](https://dart.dev/language/functions)는 두 층으로 읽는다. 생성자 78곳은 필수이면서 널을 허용하고 53곳은 이름 있는 선택 인수이면서 널을 허용하지 않는다. 생성자에서 위치 기반 선택 콜백은 한 곳이다. 생성자 콜백 1,149개 안의 인수는 위치 기반 필수 1,131개, 이름 있는 필수 36개와 이름 있는 선택 24개다. 필수 콜백 자체도 널 허용 입력을 받아 널 허용 결과를 반환할 수 있다.

| 범위 | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 명명 인수 포함 | 선택 인수 포함 | 널 허용 인수 포함 | 널 허용 결과 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 생성자 | 348 | 535 | 183 | 51 | 24 | 7 | 1 | 21 | 9 | 128 | 102 |
| 메서드 | 108 | 168 | 48 | 16 | 9 | 0 | 1 | 22 | 18 | 57 | 13 |
| 최상위 함수 | 2 | 17 | 11 | 3 | 1 | 0 | 0 | 1 | 1 | 7 | 0 |
| 기록 입력 | 458 | 720 | 242 | 70 | 34 | 7 | 2 | 44 | 28 | 192 | 115 |
| 멤버 세터 별도 | 40 | 25 | 2 | 2 | 0 | 0 | 0 | 0 | 0 | 2 | 1 |

숫자 열은 선언한 인수 수별 콜백 위치다. 마지막 네 속성은 겹친다. 기록 입력 중 널 허용 결과 115개 가운데 77개는 바깥 함수도 널을 허용한다. 나머지 38개는 콜백이 널을 허용하지 않아도 결과로 널을 받을 수 있다. 생성자 부분집합은 102개가 72개와 30개로 갈린다.

## 반환 형태와 중첩

| 결과 | 생성자 | 메서드 | 최상위 함수 | 기록 입력 | 멤버 세터 별도 |
| --- | --- | --- | --- | --- | --- |
| `void` | 755 | 188 | 7 | 950 | 59 |
| `Widget` | 172 | 22 | 16 | 210 | 0 |
| `bool` | 49 | 34 | 2 | 85 | 4 |
| `int` | 23 | 7 | 1 | 31 | 0 |
| `double` | 18 | 3 | 0 | 21 | 1 |
| `String` | 17 | 1 | 0 | 18 | 0 |
| `Color` | 1 | 0 | 0 | 1 | 0 |
| `Future` | 13 | 42 | 1 | 56 | 0 |
| `FutureOr` | 6 | 8 | 4 | 18 | 0 |
| `Iterable` | 6 | 8 | 0 | 14 | 0 |
| `List` | 10 | 0 | 0 | 10 | 0 |
| `other` | 79 | 37 | 3 | 119 | 5 |

널 허용을 포함한 바깥 반환 이름별 집계다. `other`에는 경로, 로케일, 기하, 열거형 결정과 타입 매개변수가 있다. 위젯 결과 210개 중 24개가 널을 허용한다. 퓨처 56개 중 2개는 퓨처 자체의 널을 허용한다. 널 허용 값으로 완료되는 퓨처, 널 퓨처, 오류와 대기 중 계산은 영향이 다르다. [`FutureOr`](https://api.dart.dev/dart-async/FutureOr-class.html)는 동기 또는 퓨처로 해석될 수 있다. `void` 반환만으로 부수 효과나 비동기 작업의 부재를 판정할 수 없다.

입력 23,623곳에서 함수 타입 출현은 1,575개다. 바깥 1,533개와 그 안의 34개, 맵 타입 안의 8개를 구분한다. 생성자에 한정하면 바깥 시그니처 17개가 중첩 함수 18개를 담는다. 기록 입력에서 함수 자체가 직접 제네릭인 것은 [`WidgetsApp.pageRouteBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L256)뿐이다. 호출 시 타입 매개변수를 바인딩하고 전달한 안쪽 빌더와 반환한 페이지 경로를 구분한다.

| 맵 입력 | 해석 표시 |
| --- | --- |
| [`cupertino.CupertinoApp.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L163) | `Map<String, Widget Function(BuildContext)>` |
| [`cupertino.CupertinoTabView.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/tab_view.dart#L51) | `Map<String, Widget Function(BuildContext)>?` |
| [`material.MaterialApp.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L232) | `Map<String, Widget Function(BuildContext)>` |
| [`semantics.SemanticsProperties.new.customSemanticsActions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1802) | `Map<CustomSemanticsAction, void Function()>?` |
| [`widgets.WidgetsApp.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L348) | `Map<String, Widget Function(BuildContext)>` |
| [`widgets.SliverSemantics.new.customSemanticsActions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4503) | `Map<CustomSemanticsAction, void Function()>?` |
| [`widgets.Semantics.new.customSemanticsActions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7892) | `Map<CustomSemanticsAction, void Function()>?` |
| [`widgets.CallbackShortcuts.new.bindings`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L1179) | `Map<ShortcutActivator, void Function()>` |

## 별칭 식별과 다른 선언


[타입 별칭](https://dart.dev/language/typedefs)은 치환된 시그니처 비교 전에 선언 식별자로 대응한다. 이름 276개가 요소 278개를 가리킨다. [개발자 타임라인 별칭](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/timeline.dart#L97)은 인벤토리의 별칭 집합 밖에서 온다. 이름이 같은 두 쌍이 이름과 요소 수의 차이를 설명한다.

- [Material의 `RefreshCallback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/refresh_indicator.dart#L41)과 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/refresh.dart#L226)는 모두 인수 없이 `Future<void>`를 반환한다. 각각의 활성 준비, 레이아웃과 완료 조건은 별개다.
- [엔진의 `ImageDecoderCallback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2274)은 이미지를 받아 `void`를 반환한다. [페인팅 별칭](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L208)은 불변 버퍼와 선택적 대상 크기 함수를 받아 `Future<Codec>`를 돌려준다. 이름만 맞추면 데이터 흐름의 방향을 거꾸로 볼 수 있다.

별도 집계에서 필드 773개, 변수 9개, 게터 결과 95개, 메서드 결과 12개와 별칭 346개 중 328개가 직접 함수 타입이다. 이 선언 형태 1,217개 안에 함수가 추가로 41회 나온다. 그 밖의 필드 일곱 개와 게터 결과 두 개도 중첩 함수를 담는다. 별도 선언 형태 인벤토리에서 총 1,267회다. 같은 콜백이 이 위치들을 모두 거칠 수 있어 이벤트 수로 합산하지 않는다.

변환에서는 참조, 계기, 조건, 페이로드 구조, 결과 경로, 효과 근거와 무효화를 분리한다. 지원 목적지는 [모델 검토](flutter-model.md)를 따른다. 미확인 앱 클로저는 미해결로 둔다. 선언만으로 관측값, 재구성, 프레임이나 검증 판정을 만들 수 없다.
