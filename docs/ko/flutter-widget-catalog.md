[English](../en/flutter-widget-catalog.md) | [简体中文](../zh-CN/flutter-widget-catalog.md) | 한국어

# Flutter 위젯 목록과 SDK 범위

[이름으로 위젯 찾기](flutter-widget-lookup.md) · [입력 추적](flutter-widget-counts.md) · [조회 사례](flutter-widget-comparisons.md)

구체 위젯 소유자 173개는 [컨트롤 사례](flutter-scenarios.md), 나머지 371개는 [기타 위젯 사례](flutter-widget-scenarios.md)에서 찾는다. 두 집합은 Flutter 3.50.4의 공개 구체 위젯 클래스 544개를 중복 없이 나눈다. 이 중 [공식 색인](https://docs.flutter.dev/reference/widgets)에 있는 클래스는 203개다. 여기서는 정적 대조를 수행했다. 앱 도달성, 렌더링과 플랫폼 검증은 별개다.

## 타입을 한 번만 세기

[143734198](https://github.com/de-novo/dui/tree/143734198f8cd3d5e072447303c321db342a2c2c)에서 [고정 기준](flutter-audit.md), [공개 경로 판별](flutter-declarations.md), [바인딩 소유자](flutter-bindings.md)를 따른다. 분석 단위의 클래스 선언 3,484개 중 931개는 [`Widget`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart) 자체이거나 해석된 상위 타입에 이를 포함한다. 구현 인터페이스를 포함하고 여러 경로로 공개된 같은 선언은 하나로 센다. 931개 중 진입 라이브러리가 공개한 선언은 577개다. 나머지는 비공개 343개와 이름은 공개형이나 해당 경로 밖인 11개다. 후자에는 조건부 대안과 창 API가 있다. 선택 분기를 남기고 동명 선언을 합치지 않는다.

추상 클래스 33개는 앱 하위 타입 분석용으로 남긴다. 다음 표는 구체 타입을 정의 라이브러리와 왼쪽부터 처음 맞는 상위 타입으로 나눈다. `ProxyWidget` 열은 앞의 두 하위 집합을 뺀다. `RootWidget`과 `ViewCollection`은 다른 경로다.

| 라이브러리 | `StatefulWidget` | `StatelessWidget` | `RenderObjectWidget` | `InheritedWidget` | `ParentDataWidget` | `ProxyWidget` | 기타 | Σ | 바인딩 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 117 | 51 | 100 | 18 | 6 | 3 | 2 | 297 | 11 |
| material | 74 | 64 | 0 | 51 | 0 | 0 | 0 | 189 | 116 |
| cupertino | 38 | 17 | 0 | 3 | 0 | 0 | 0 | 58 | 46 |
| Σ | 229 | 132 | 100 | 72 | 6 | 3 | 2 | 544 | 173 |

구체 타입이어도 공개 생성을 하거나 모바일에서 쓸 수 있다는 보장은 없다. [`SelectableRegionSelectionStatusScope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3524)는 생성자가 비공개뿐이다. 생산자 아래에서 상속 값을 본다. [`PlatformSelectableRegionContextMenu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart)는 IO 분기에서 구성 시 예외를 던진다. [`AppKitView`와 `HtmlElementView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart)는 다른 플랫폼용이다. 지원 중단 예정인 `ButtonBar`, `RawKeyboardListener`, `WillPopScope`도 집계에 남긴다. 앱이 도달하는 호출 지점과 내부 래퍼는 각각 재확인한다.

[독립 패키지](flutter-packages.md)는 자체 소스에서 Material 190개, Cupertino 59개 구체 위젯 클래스를 공개한다. 비교에서 늘어난 이름은 `MaterialUiCompatibilityBridge`와 `CupertinoUiCompatibilityBridge`다. 이름을 찾거나 래퍼를 셀 때 먼저 해석된 패키지 URI를 기록한다.

## 카탈로그 항목 대조

[카탈로그](https://docs.flutter.dev/ui/widgets)와 분류 페이지 14개의 표기는 Flutter 3.50 및 2026-12-09이고 영문 색인은 3.50 및 2026-05-05다. 2026-12-28 KST 검토에서 색인 URL은 프레임워크 위젯 114개, 서비스 1개, `material_ui` 53개, `cupertino_ui` 61개다. 각 API를 라이브러리·종류·멤버별로 고정 SDK와 패키지 잠금 판본에 대조한다. `latest` URL은 바뀔 수 있다. 두 판별 결과의 대상 분류는 일치했다.

| 페이지 | 항목 | URL ∪ | 구체 타입 ∪ | 바인딩 | 그 외 구체 타입 |
| --- | --- | --- | --- | --- | --- |
| [index](https://docs.flutter.dev/reference/widgets) | 229 | 229 | 203 | 87 | 116 |
| [accessibility](https://docs.flutter.dev/ui/widgets/accessibility) | 3 | 3 | 3 | 0 | 3 |
| [animation](https://docs.flutter.dev/ui/widgets/animation) | 29 | 29 | 26 | 0 | 26 |
| [assets](https://docs.flutter.dev/ui/widgets/assets) | 4 | 4 | 3 | 0 | 3 |
| [async](https://docs.flutter.dev/ui/widgets/async) | 2 | 2 | 2 | 0 | 2 |
| [basics](https://docs.flutter.dev/ui/widgets/basics) | 11 | 11 | 11 | 6 | 5 |
| [cupertino](https://docs.flutter.dev/ui/widgets/cupertino) | 61 | 61 | 47 | 40 | 7 |
| [input](https://docs.flutter.dev/ui/widgets/input) | 4 | 4 | 4 | 1 | 3 |
| [interaction](https://docs.flutter.dev/ui/widgets/interaction) | 12 | 12 | 12 | 0 | 12 |
| [layout](https://docs.flutter.dev/ui/widgets/layout) | 46 | 46 | 44 | 4 | 40 |
| [material](https://docs.flutter.dev/ui/widgets/material) | 28 | 28 | 24 | 24 | 0 |
| [painting](https://docs.flutter.dev/ui/widgets/painting) | 10 | 10 | 10 | 0 | 10 |
| [scrolling](https://docs.flutter.dev/ui/widgets/scrolling) | 27 | 26 | 24 | 7 | 17 |
| [styling](https://docs.flutter.dev/ui/widgets/styling) | 3 | 3 | 3 | 0 | 3 |
| [text](https://docs.flutter.dev/ui/widgets/text) | 3 | 3 | 3 | 1 | 2 |
| 14 ∪ | 243 | 212 | 188 | 75 | 113 |

마지막 행은 분류 14개만 합쳤다. URL 212개가 모두 색인에 있다. 이 중 184개는 한 번, 25개는 두 번, 3개는 세 번 나온다. [스크롤](https://docs.flutter.dev/ui/widgets/scrolling)은 한 페이지에서 `CustomScrollView`를 반복한다. 색인만의 17개는 구체 클래스 15개, `ExpansionPanel`과 `TabController`다.

색인 항목 229개 중 구체 위젯 클래스를 뺀 26개의 분류는 다음과 같다. 링크 대상을 기준으로 삼는다. 예를 들어 `CupertinoCheckBox`는 `CupertinoCheckbox`를, 일반 버튼 항목은 `ButtonStyle`을 가리킨다.

| 대상 | Σ | 식별자 |
| --- | --- | --- |
| 추상 위젯 | 2 | `AnimatedWidget`, `ImplicitlyAnimatedWidget` |
| 위젯 외 클래스 | 21 | `AnimatedListState`, `AssetBundle`, `ButtonStyle`, `CupertinoColors`, `CupertinoDesktopTextSelectionControls`, `CupertinoDialogRoute`, `CupertinoDynamicColor`, `CupertinoLocalizations`, `CupertinoModalPopupRoute`, `CupertinoPage`, `CupertinoPageRoute`, `CupertinoScrollBehavior`, `CupertinoTabController`, `CupertinoTextSelectionControls`, `CupertinoTextThemeData`, `CupertinoThemeData`, `CupertinoThumbPainter`, `ExpansionPanel`, `SliverChildBuilderDelegate`, `SliverChildListDelegate`, `TabController` |
| 함수 | 2 | `showDatePicker`, `showTimePicker` |
| 이름 있는 생성자 | 1 | `FloatingActionButton.extended` |

판본 차이를 보려면 `a.card.outlined-card`를 모은다. 반복·조각 식별자를 포함한 `page + TAB + href + LF` UTF-8 레코드 472개를 바이트순 정렬한다. 페이지명은 `index`를 포함해 위 표와 같다. SHA-256은 `d95afee1707c46c2eaadae1855a14a811d2200da149cb93bb5b25532d6df158b`였다. 집계 재사용 전에 바뀐 대상을 대조한다.

## 부족한 근거 찾기

색인의 클래스 링크와 `SearchAnchor`를 포함한 [컨트롤 항목](flutter-bindings.md)의 소유자를 쓴다. 소유자별 명시된 공개 생성자를 센다. [행렬 표기](flutter-declarations.md)별 수신 타입을 선언 식별자로 연결하며 해당 표기로 도달하는 상속 멤버도 포함한다. 목적지는 등록한 모델 경로, 사유는 미변환 표기다. 나머지는 묶음 또는 쓰기 없는 항목이다.

| 색인 | 컨트롤 | 클래스 | 생성자 | 인자 | 경로 있는 클래스 | 경로 | 목적지 | 사유 | 기타 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ✓ | ✓ | 87 | 131 | 2,288 | 80 | 706 | 589 | 89 | 28 |
| ✓ | – | 116 | 163 | 1,640 | 83 | 278 | 209 | 41 | 28 |
| – | ✓ | 86 | 108 | 1,683 | 62 | 516 | 444 | 56 | 16 |
| – | – | 255 | 287 | 1,857 | 138 | 461 | 300 | 87 | 74 |
| Σ |  | 544 | 689 | 7,468 | 363 | 1,961 | 1,542 | 273 | 146 |

컨트롤 밖 371개 중 221개에 수신 경로가 739개 있다. 목적지 509개, 사유 128개, 기타 102개다. 수신 경로 없는 150개는 상속 값, 내용, 구조, 배치, 접근성과 이벤트 규칙을 확인한다. 두 목록 모두에 없는 255개 중 138개에도 경로가 이미 있다. 이름이 없다고 모두 컨트롤로 추가하면 기존 작업을 중복 집계하고 값 제공자와 보이는 부분을 혼동한다.

255개 중 117개는 조회 3개 모두에 없다. [W01–W55](flutter-widget-scenarios.md)에서 두 표시가 모두 없는 이름을 찾는다. W35와 W36부터 확인한다. 두 그룹의 타입 15개 모두 조회 3개에 없다. 키 처리기나 탐색 규칙 하나가 빠지면 초기 그림은 같아도 다음 화면이 바뀔 수 있다.
