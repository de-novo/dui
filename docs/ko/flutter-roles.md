[English](../en/flutter-roles.md) | [简体中文](../zh-CN/flutter-roles.md) | 한국어

# Flutter 선언 역할

[프레임워크 사용처](flutter-consumers.md) · [외부 호출자](flutter-sample-uses.md) · [남은 입력 검사](flutter-use-gaps.md)

[e3d68e46b](https://github.com/de-novo/dui/tree/e3d68e46b60524d0e8c4a924b296f3079bc37d5f)에서 [원본 식별자 47,664개](flutter-audit.md)마다 [소스 영역](flutter-areas.md), 인벤토리 판정, 우선 검토 질문, 보조 질문과 별도의 [가용성 검사](flutter-index.md)를 둔다. 검토 질문은 수집할 근거를 가리킨다. 현재 지원, 적용 가능성, 실행 결과는 별도 확인 대상이다.

## 인벤토리 판정

[classification.rs](../../tools/check/src/inventory/classification.rs)의 Flutter 분기를 원본 레코드에 순서대로 적용했다. 아래는 정적 대조이며 빌드나 검사기 실행은 하지 않았다. 분석기가 추가 정보를 제공하더라도 이 단계는 수집기의 선언 타입을 유지한다.

| 역할 | 근거 | 건수 |
| --- | --- | --- |
| `alias` | `constructor-field-initializer` | 7763 |
| `alias` | `dart-type-alias` | 346 |
| `container` | `constructor-parameters` | 2132 |
| `container` | `declaring-type` | 2359 |
| `style` | `declared-presentation-type` | 1464 |
| `style` | `declared-state-presentation-type` | 107 |
| `style` | `numeric-style-measure` | 101 |
| `unclassified` | `dart-member-effect-not-reviewed` | 5684 |
| `unclassified` | `resolve-constructor-and-inherited-arguments` | 4635 |
| `unclassified` | `screen-effect-not-reviewed` | 10379 |
| `value` | `enum-constant` | 910 |
| `value` | `library-constant` | 120 |
| `value` | `static-dart-constant` | 11664 |

`unclassified` 20,698건은 콜백·상속 인자·계산·조회와 다른 입력을 포함한다. `alias` 8,109건도 보존한다. 초기화 인자가 화면 필드를 변경할 수 있다. [스타일 대조](flutter-style-gaps.md)에서 `style` 1,672건과 등록 표기가 없는 공개 후보 23건을 다룬다.

## 개별 판정 재현

1. 우선 수집기 해시를 대조한다. 파일, 행, 열을 가진 `identity`를 쓴다. 종류, 상위 선언, 실제 타입, 쓰기 인자, 공개 이름 공간, 폐기, 접근 제한, 가져오기 조건과 [인자 경로](flutter-values.md)를 보존한다. 상속 멤버는 선언 타입과 수신 타입 모두를 기록한다.
2. [파일 표](flutter-areas.md)에서 관측할 동작을 찾고 아래 표에서 선언별로 필요한 근거를 찾는다. 이름이나 영역으로만 정한 판정은 탐색 단서다. 화면 영향으로 확정하기 전에 실제 본문과 소비자를 확인한다.
3. 우선 질문만으로 집계하되 해당하는 모든 질문을 남긴다. 질문 하나 38,910건, 둘 7,703건, 셋 998건, 넷 53건이다. 질문이 여러 개인 8,754건도 한 번씩 센다.
4. 공개 여부는 따로 확인한다. 46,852건은 선언 또는 소유자가 공개된다. 나머지 812건은 선언 636개와 생성자 인자 176개다. 공개되지 않은 경우 일반 공개 API로 주장할 수 없으나 프레임워크 내부 값을 설명할 수 있다.

## 선언, 값 범위와 실행 멤버

아래 행을 먼저 적용하고 처음 일치하면 멈춘다. 해석한 타입의 가장 바깥 null 허용 접미사를 빼고 비교하되 원래 접미사는 조건으로 남긴다.

| ID | 우선 | 선택과 근거 |
| --- | --- | --- |
| `scope` | 80 | `X00`만 해당한다. 스냅샷 재현용으로만 둔다. |
| `owner` | 2338 | `dart-class`. 클래스, 믹스인, 열거형, 확장 타입과 접근을 확인한다. |
| `ctor` | 2131 | `dart-constructor`. 팩토리·리디렉션·허용 인자와 실제 객체를 확인한다. |
| `alias` | 344 | `dart-alias`. 원래 이름과 펼친 시그니처를 보존한다. |
| `enum` | 910 | `dart-enum-value`. 소유자, 판본, 접근과 유효 부분집합을 확인한다. |
| `icon` | 10147 | `IconData` 타입의 인벤토리 값이다. 글꼴군, 패키지, 코드 포인트와 방향을 남긴다. |
| `keycode` | 713 | `LogicalKeyboardKey` 또는 `PhysicalKeyboardKey` 타입 값이다. 이벤트 사용을 추적한다. |
| `constant` | 924 | 다른 인벤토리 값이다. 속성값으로 쓰기 전에 선택과 입력 단위를 추적한다. |
| `read` | 2983 | 최상위를 포함한 읽기 선언이다. 식별자, 읽은 상태와 시각을 기록한다. |
| `build` | 341 | `Widget` 반환 메서드나 함수다. 실행, 반환 슬롯과 장착된 하위 트리를 확인한다. |
| `effect` | 2769 | `void` 또는 `Future<void>` 반환 메서드나 함수다. 호출, 부수 효과와 취소를 확인한다. |
| `compute` | 4102 | 나머지 메서드와 함수다. 인자, 반환, 예외와 상태 변화를 기록한다. |

## 값과 동작에 대한 질문


남은 19,882건은 생성자 인자 12,398개, 필드 6,832개, 멤버 쓰기 563개, 변수 87개, 최상위 쓰기 2개다. 쓰기는 유일한 인자의 타입을 쓴다. 아래 순서로 일치한 모든 항목을 기록한다. 바깥 이름이라고 명시하지 않으면 해석된 타입 이름 전체를 비교한다. 파일 코드는 [소스 영역](flutter-areas.md) 전용이다. 여기서 `Builder`와 콜백은 호출 가능한 값을 뜻한다.

| ID | 우선 | 전체 | 선택과 근거 |
| --- | --- | --- | --- |
| `semantics` | 894 | 894 | `U05 S01 W02`, 대소문자 구분 없이 경로에 `semantics` 또는 `accessibility`가 있거나 타입이 `Semantics`, `Accessibility`로 시작한다. 의미 트리 노출을 확인한다. |
| `stateValue` | 407 | 407 | 아래 상태 타입의 바깥 이름이다. 활성 상태 전체에 대한 유효값을 확인한다. |
| `builder` | 280 | 280 | `Widget` 또는 `Widget?` 반환 함수다. 슬롯, null과 생성 조건을 기록한다. |
| `callback` | 1566 | 1977 | 모든 호출 가능 값이다. 존재, 입력, 전달과 반환 데이터를 포함한 결과를 추적한다. |
| `composition` | 2049 | 2082 | 타입 또는 분석기 상위 타입이 `Widget`, `Key`, `RenderObject`이거나 `LocalKey`, 바깥 `GlobalKey`, `List<Widget>`, `Iterable<Widget>`이다. 식별자와 순서를 유지한다. |
| `input` | 1954 | 2401 | `S02 S03 G01 U04 W04` 또는 입력 타입이다. 적중, 포커스, 편집 또는 제스처 전달을 확인한다. |
| `state` | 375 | 444 | 아래 상태 이름이다. 실제 조건, 제어값 또는 전환을 확인한다. |
| `environment` | 467 | 590 | `U06 F02 W07` 또는 환경 타입이다. 출처, 재지정 순위와 변경 신호를 기록한다. |
| `time` | 1013 | 1372 | `A01 A02 A03 W03 M05 R05` 또는 시간 타입의 바깥 이름이다. 실제 시계를 확인한다. |
| `geometry` | 1687 | 2052 | 배치 타입 또는 치수 이름의 `int`, `double`이다. 제약, 단위와 계산한 기하를 기록한다. |
| `appearance` | 4585 | 6570 | 스타일 후보, 연결·묶음 대상, 아래 필드 전달, 표현 타입 또는 수치 측정 이름이다. 우선값과 적용 조건을 확인한다. |
| `resource` | 138 | 175 | `S04 P01` 또는 리소스 타입의 바깥 이름이다. 번들, 로딩, 글꼴 또는 디코드 프레임을 확인한다. |
| `infrastructure` | 482 | 621 | `F03 F04 F05 U07 S07 P04 R04 W11`. 화면 입력으로 채택하기 전에 소비자를 찾는다. |
| `opaque` | 126 | 248 | 알 수 없거나 유효하지 않은 타입, `T`, `Object` 또는 `dynamic`이다. 치환과 미해결 값을 남긴다. |
| `gate` | 1148 | 2405 | `bool`. 참·거짓, 허용된 null과 소비자의 분기를 확인한다. |
| `payload` | 1846 | 6357 | `String`, `int`, `double`, 분석기 열거형 또는 바깥 `Map`, `Set`, `List`, `Iterable`, `Future`, `Stream`이다. 내용, 상태 또는 계산에 쓰이는 방식을 확인한다. |

필드 전달은 [이름 일치, 선언 필드 일치 또는 값 유지 전달](flutter-values.md) 중 연결·묶음 필드에 도달한 경우다. 파생 표현식은 별도 값이 필요하다. 표현 타입은 [dart_input](../../tools/check/src/inventory/classification.rs)의 일반 54개와 상태 의존 5개, 아래 추가 타입을 포함한다. 수치 이름 16개는 `double` 또는 `int`여야 한다. 이름은 단서로만 쓴다.

| ID | 목록 |
| --- | --- |
| stateValue | `WidgetState`, `WidgetStateBorderSide`, `WidgetStateColor`, `WidgetStateMouseCursor`, `WidgetStateOutlinedBorder`, `WidgetStateProperty`, `WidgetStateTextStyle`, `WidgetStatesController` |
| input | `DragStartBehavior`, `FocusNode`, `FocusScopeNode`, `GestureRecognizer`, `GestureTapCallback`, `HitTestBehavior`, `KeyEvent`, `MaterialTapTargetSize`, `MouseCursor`, `PageController`, `ScrollBehavior`, `ScrollController`, `ScrollViewKeyboardDismissBehavior`, `TextEditingController`, `TextEditingValue`, `TextInputAction`, `TextInputFormatter`, `TextInputType`, `TextSelection` |
| state | `active`, `autofocus`, `checked`, `currentIndex`, `disabled`, `enabled`, `errorText`, `expanded`, `focused`, `groupValue`, `hovered`, `initialIndex`, `initiallyExpanded`, `isError`, `isExpanded`, `isSelected`, `loading`, `obscureText`, `obscured`, `pressed`, `readOnly`, `restorationId`, `selected`, `selectedIndex`, `tristate`, `visible` |
| environment | `Brightness`, `BuildContext`, `CupertinoThemeData`, `FlutterView`, `Locale`, `MediaQueryData`, `TargetPlatform`, `TextDirection`, `TextScaler`, `ThemeData`, `ViewConfiguration` |
| time | `Animation`, `AnimationController`, `AnimationStyle`, `Curve`, `CurvedAnimation`, `Duration`, `ScrollPhysics`, `Simulation`, `SpringDescription`, `TickerProvider` |
| geometry | `Alignment`, `AlignmentGeometry`, `Axis`, `AxisDirection`, `BoxConstraints`, `BoxFit`, `CrossAxisAlignment`, `EdgeInsets`, `EdgeInsetsDirectional`, `EdgeInsetsGeometry`, `FlexFit`, `MainAxisAlignment`, `MainAxisSize`, `Offset`, `RRect`, `Radius`, `Rect`, `ScrollCacheExtent`, `Size`, `SliverConstraints`, `SliverGeometry`, `StackFit`, `TextBaseline`, `VerticalDirection`, `VisualDensity`, `WrapAlignment`, `WrapCrossAlignment` |
| geometry (이름) | `aspectRatio`, `bottom`, `cacheExtent`, `flex`, `height`, `itemExtent`, `left`, `maxHeight`, `maxWidth`, `minHeight`, `minWidth`, `radius`, `right`, `runSpacing`, `spacing`, `top`, `width` |
| appearance (+) | `BorderDirectional`, `BorderSide`, `BorderStyle`, `BoxDecoration`, `BoxShadow`, `ButtonStyle`, `ColorScheme`, `FontFeature`, `InputDecoration`, `LinearGradient`, `MenuStyle`, `Paint`, `RadialGradient`, `Shader`, `Shadow`, `SweepGradient`, `WidgetStateColor` |
| resource | `AssetBundle`, `FontLoader`, `IconData`, `ImageConfiguration`, `ImageInfo`, `ImageProvider`, `ImageShader`, `ImageStream`, `ImageStreamCompleter` |

## 나머지 바깥 타입


앞의 질문에 해당하지 않는 865건은 바깥 타입 192개에 속한다. 아래의 서로 겹치지 않는 분류를 적용하고 해당 관측을 요구한다.

| ID | 행 | 타입 | 검사 |
| --- | --- | --- | --- |
| `themes` | 23 | `ActionIconThemeData`, `AppBarThemeData`, `BottomAppBarThemeData`, `ButtonBarThemeData`, `CapturedThemes`, `CardThemeData`, `DialogThemeData`, `InputDecorationThemeData`, `ListTileThemeData`, `PageTransitionsTheme`, `TabBarThemeData`, `Typography` | 선택과 기본값 |
| `host` | 72 | `AndroidViewController`, `AppKitViewController`, `BaseWindowController`, `DialogWindowController`, `DialogWindowControllerDelegate`, `PlatformViewController`, `PlatformViewsRegistry`, `PopupWindowController`, `PopupWindowControllerDelegate`, `SatelliteWindowController`, `SatelliteWindowControllerDelegate`, `SensitiveContentHost`, `SystemUiOverlayStyle`, `TooltipWindowController`, `TooltipWindowControllerDelegate`, `UiKitViewController`, `WindowController`, `WindowControllerDelegate`, `WindowPositioner`, `WindowPositionerConstraintAdjustment`, `WindowingOwnerLinux`, `WindowingOwnerMacOS`, `WindowingOwnerWin32` | 호스트 소유권과 기능 |
| `events` | 184 | `AutofillClient`, `ClipboardStatusNotifier`, `ContentInsertionConfiguration`, `ContextMenuButtonItem`, `ContextMenuButtonKind`, `DragEndDetails`, `DragStartDetails`, `DragUpdateDetails`, `EditableTextState`, `HitTestResult`, `Intent`, `LogicalKeyboardKey`, `MagnifierController`, `MenuSerializableShortcut`, `PointerDownEvent`, `PointerUpEvent`, `SearchController`, `SelectableRegionState`, `SelectionContainerDelegate`, `SelectionGeometry`, `SelectionListenerNotifier`, `SelectionPoint`, `SelectionRegistrar`, `SpellCheckConfiguration`, `SpellCheckResults`, `SpellCheckService`, `TextBoundary`, `TextMagnifierConfiguration`, `TextRange`, `TextSelectionControls`, `TextSelectionDelegate`, `TextSelectionGestureDetectorBuilderDelegate`, `TextSelectionToolbarAnchors`, `ToolbarOptions`, `UndoHistoryController`, `UndoHistoryValue` | 이벤트, 선택 또는 편집 결과 |
| `route` | 101 | `BackButtonDispatcher`, `CupertinoTabController`, `HeroController`, `MenuController`, `OverlayPortalController`, `RouteInformation`, `RouteInformationParser`, `RouteInformationProvider`, `RouteSettings`, `RouterConfig`, `RouterDelegate`, `TabController`, `TransitionDelegate` | 목적지, 스택과 결과 |
| `geometry2` | 34 | `ChildVicinity`, `FloatingLabelAlignment`, `FlowDelegate`, `Matrix4`, `MultiChildLayoutDelegate`, `ParentData`, `RSuperellipse`, `RelativeRect`, `SingleChildLayoutDelegate`, `SliverGridDelegate`, `TableColumnWidth`, `ViewConstraints`, `ViewPadding` | 실측 배치와 변환 |
| `paint` | 135 | `AnimatedIconData`, `BackdropKey`, `ContainerLayer`, `CustomClipper`, `CustomPainter`, `EngineLayer`, `FragmentShader`, `GradientTransform`, `ImageFilterConfig`, `InputBorder`, `InteractiveInkFeatureFactory`, `LayerLink`, `LinearBorderEdge`, `MaterialInkController`, `NotchedShape`, `ParagraphStyle`, `Path`, `Picture`, `PictureRecorder`, `RangeSliderThumbShape`, `RangeSliderTickMarkShape`, `RangeSliderTrackShape`, `RangeSliderValueIndicatorShape`, `RenderEditablePainter`, `ScrollbarPainter`, `SliderComponentShape`, `SliderTickMarkShape`, `SliderTrackShape`, `SnapshotController`, `SnapshotPainter`, `TableBorder` | 내용, 레이어와 그리기 순서 |
| `runtime` | 15 | `Allocator`, `DisposableBuildContext`, `MessageCodec`, `MethodChannel`, `StackTrace`, `WidgetsBinding` | 수명 또는 전송 |
| `temporal` | 28 | `ChipAnimationStyle`, `FloatingActionButtonAnimator`, `FloatingHeaderSnapConfiguration`, `OverScrollHeaderStretchConfiguration`, `Tolerance` | 실제 경과 시간과 한계 |
| `scroll` | 119 | `CarouselController`, `DraggableScrollableController`, `FixedExtentScrollController`, `ListWheelChildDelegate`, `ListWheelChildManager`, `PersistentHeaderShowOnScreenConfiguration`, `RenderSliverBoxChildManager`, `ScrollActivityDelegate`, `ScrollContext`, `ScrollDragController`, `ScrollMetrics`, `ScrollPosition`, `ScrollableDetails`, `ScrollableState`, `SliverChildDelegate`, `SliverOverlapAbsorberHandle`, `SliverPersistentHeaderDelegate`, `TabBarScrollController`, `TreeSliverController`, `TreeSliverIndentationType`, `TwoDimensionalChildDelegate`, `ViewportOffset` | 뷰포트, 캐시와 위치 |
| `modeldata` | 83 | `CalendarDelegate`, `ChildType`, `DataTableSource`, `DateTime`, `DateTimeRange`, `InlineSpan`, `PlaceholderSpan`, `RangeLabels`, `RangeValues`, `TextSpan`, `TimeOfDay` | 데이터 치환과 소비 |
| `dependencies` | 48 | `ChangeNotifier`, `ExpansibleController`, `Listenable`, `PageStorageBucket`, `RadioGroupRegistry`, `RestorationBucket`, `RestorationManager`, `ValueListenable`, `ValueNotifier` | 관측과 복원 |
| `asset` | 23 | `File`, `Float32List`, `Float64List`, `HTMLImageElement`, `Image`, `ImmutableBuffer`, `Int32List`, `Uint16List`, `Uint8List`, `Uri`, `WebImageInfo` | 리소스 해석과 입력 |

## 미해결 값과 검사


`opaque` 우선 판정 126개는 인자 75개, 필드 45개와 쓰기 6개다. 바깥 물음표를 제거한 타입은 `T` 66개, `Object` 52개와 `dynamic` 8개다. 보조 역할까지 포함한 248개 모두 실제 타입이나 소비 코드를 확인해야 한다. 아래는 126건의 마지막 경로 구간별 검토다.

| 이름 | 행 | 검사 |
| --- | --- | --- |
| `heroTag`, `groupId`, `id`, `tapRegionGroupId` | 25 | 재빌드 간 식별자, 동등성, 충돌과 재사용 |
| `arguments`, `state`, `creationParams` | 13 | 화면 전달 데이터 또는 플랫폼 뷰 코덱과 수신자 |
| `inputDecorationTheme` | 5 | 실제 생성자의 래퍼, 데이터, null과 잘못된 입력 |
| `value`, `initialValue`, `initialSelection`, `initialOpenPanelValue`, `defaultValue` | 56 | 구체 제네릭 타입, 동등성, 선택·복원 상태와 실제 용도 |
| `initialData`, `data`, `error`, `content`, `start`, `end` | 13 | 비동기 스냅샷, 항목 스키마, 구간과 표시 분기 |
| `debugCreator`, `debugOwner`, `metaData`, `annotation` | 10 | 진단 맥락 또는 앱의 적중·조회 데이터 |
| `notifier`, `layer`, `viewController` | 4 | 수명, 알림, 유지한 레이어와 외부 뷰 소유자 |

`inputDecorationTheme`은 null 가능 객체 인자를 `InputDecorationTheme`, `InputDecorationThemeData`와 대조한다. [날짜](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker_theme.dart#L84), [시간](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time_picker_theme.dart#L69), [드롭다운 테마](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_theme.dart#L38), [드롭다운](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L210)의 단언과 [폼 필드 전달](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L125)을 확인한다. 생략, null, 지원하는 두 형태와 무관한 객체를 시험한다. 디버그 거부와 이후 타입 변환·대체를 나눈다.

| 경로 | 소스 | 형식 | 영역 | 인벤토리 | 질문 |
| --- | --- | --- | --- | --- | --- |
| `widgets.Semantics.onTap` | [L7871C5](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7871) | `dart-parameter` | `W12` | `unclassified` | `semantics`, `callback` |
| `material.Slider.onChanged` | [L227C5](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L227) | `dart-parameter` | `M09` | `alias` | `callback` |
| `material.Slider.onChanged` | [L317C31](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L317) | `dart-field` | `M09` | `unclassified` | `callback` |
| `material.TextField.scrollPadding` | [L300C5](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L300) | `dart-parameter` | `M03` | `alias` | `geometry`, `appearance` |
| `material.TextField.scrollPadding` | [L694C20](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L694) | `dart-field` | `M03` | `style` | `geometry`, `appearance` |
| `material.ColorScheme.onPrimary` | [L726C5](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L726) | `dart-parameter` | `M02` | `alias` | `appearance` |
| `material.ColorScheme.onPrimary` | [L840C15](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L840) | `dart-field` | `M02` | `style` | `appearance` |
| `dart:ui.Paint.maskFilter` | [L1572C3](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1572) | `dart-getter` | `U02` | `unclassified` | `read` |
| `dart:ui.Paint.maskFilter` | [L1589C3](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1589) | `dart-setter` | `U02` | `style` | `appearance` |
| `widgets.Text.build` | [L722C3](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L722) | `dart-method` | `W08` | `unclassified` | `build` |
| `widgets.Text.data` | [L508C5](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L508) | `dart-parameter` | `W08` | `alias` | `payload` |
| `widgets.Text.data` | [L578C17](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L578) | `dart-field` | `W08` | `unclassified` | `payload` |
| `widgets.Text.maxLines` | [L562C5](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L562) | `dart-parameter` | `W08` | `alias` | `appearance`, `payload` |
| `widgets.Text.maxLines` | [L675C14](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L675) | `dart-field` | `W08` | `unclassified` | `appearance`, `payload` |

재검토 시 스냅샷 순서로 식별자마다 한 줄씩 헤더 없이 비교한다. `identity`, 영역 ID, 소문자 인벤토리 역할, 근거 코드, 우선순위 순으로 쉼표로 이은 질문 ID를 탭으로 구분한다. 각 줄 끝에 LF를 두고 UTF-8로 해시한다. SHA-256은 `cff5d6b8dd0a320d524e12d4c4c755c9c9ac0cf55e4dec258f1b3de9dad0efc6`다. [인벤토리 지침](platform-inventory.md)에 따라 전체 행 근거는 로컬에 둔다.
