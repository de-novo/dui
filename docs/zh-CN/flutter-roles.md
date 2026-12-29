[English](../en/flutter-roles.md) | 简体中文 | [한국어](../ko/flutter-roles.md)

# Flutter 声明角色

[框架使用方](flutter-consumers.md) · [其他调用方](flutter-sample-uses.md) · [待查输入](flutter-use-gaps.md)

在 [e3d68e46b](https://github.com/de-novo/dui/tree/e3d68e46b60524d0e8c4a924b296f3079bc37d5f)，对 [47,664 个源标识](flutter-audit.md)逐一分配[源码范围](flutter-areas.md)、清单判定、主要和次要核查问题，并单独[检查可用性](flutter-index.md)。问题指明需收集的证据。支持、适用性及运行结果仍需另行核实。

## 清单判定

按 [classification.rs](../../tools/check/src/inventory/classification.rs) 中 Flutter 分支的顺序检查源记录。以下是静态核对，未构建或运行检查器。即使分析器后续提供更多信息，本轮也保留收集器声明类型。

| 角色 | 理由 | 记录 |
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

20,698 条 `unclassified` 包括回调、继承参数、计算、读取和其他输入。另保留 8,109 条 `alias`，初始化形参可能改变屏幕字段。[样式核对](flutter-style-gaps.md)覆盖 1,672 条 `style` 判定与 23 个无同名登记的公开候选。

## 重建逐项判定

1. 先核对收集器摘要。使用含文件、行、列的 `identity`。保留种类、所属声明、实际类型、写入参数、导出命名空间、弃用、访问限制、导入条件和[参数路径](flutter-values.md)。继承成员同时记录声明和接收类型。
2. 在[文件表](flutter-areas.md)选择观测问题，再从下表确定声明所需证据。仅凭名称或范围的分类只是检索线索。确认屏幕效果前检查实际实现与消费处。
3. 仅按首个问题计数，保留所有匹配问题供后续核查。单项 38,910 条、双项 7,703 条、三项 998 条、四项 53 条。多项的 8,754 条仍各计一次。
4. 单独核查可见性。46,852 条具有导出声明或归属。其余 812 条含 636 个声明和 176 个构造参数。缺少导出时不能宣称通用公开 API，仍可解释框架内部值。

## 声明、取值域与可执行成员

先按以下顺序处理，命中即停止。比较解析类型时移除最外层可空后缀，另将原后缀留作条件。

| ID | 首项 | 选择与证据 |
| --- | --- | --- |
| `scope` | 80 | 仅 `X00`。保留该行复现快照。 |
| `owner` | 2338 | `dart-class`。检查类、混入、枚举或扩展类型与访问条件。 |
| `ctor` | 2131 | `dart-constructor`。解析工厂、重定向、允许的参数及真实对象。 |
| `alias` | 344 | `dart-alias`。保留原拼写与展开签名。 |
| `enum` | 910 | `dart-enum-value`。核实归属、版本、访问及生效子集。 |
| `icon` | 10147 | `IconData` 类型清单值。保留字体族、包、码位与方向。 |
| `keycode` | 713 | `LogicalKeyboardKey` 或 `PhysicalKeyboardKey` 类型值。跟踪事件使用。 |
| `constant` | 924 | 其他清单值。作属性值前跟踪选择过程和输入单位。 |
| `read` | 2983 | 含顶层的读取声明。记录标识、状态与读取时间。 |
| `build` | 341 | 返回 `Widget` 的方法或函数。核实调用、返回槽与挂载子树。 |
| `effect` | 2769 | 返回 `void` 或 `Future<void>` 的方法或函数。检查调用、副作用与取消。 |
| `compute` | 4102 | 其余方法和函数。记录输入、返回、异常及状态改变。 |

## 取值和行为问题


其余 19,882 条包含 12,398 个构造参数、6,832 个字段、563 个成员写入、87 个变量与 2 个库写入。写入取唯一参数类型。按以下顺序记录所有匹配。未指定外层名时按完整解析类型名比较。文件代码仅指[源码范围](flutter-areas.md)。此处 `Builder` 和回调指可调用的值。

| ID | 首项 | 全部 | 选择与证据 |
| --- | --- | --- | --- |
| `semantics` | 894 | 894 | `U05 S01 W02`，路径含 `semantics` 或 `accessibility` 且忽略大小写，或类型以 `Semantics`、`Accessibility` 开头。确认语义树暴露。 |
| `stateValue` | 407 | 407 | 下列状态类型的外层名。按完整活动集合解析生效值。 |
| `builder` | 280 | 280 | 返回 `Widget` 或 `Widget?` 的函数。记录槽、空值和构造条件。 |
| `callback` | 1566 | 1977 | 全部可调用值。跟踪存在性、输入、传递及返回数据等结果。 |
| `composition` | 2049 | 2082 | 类型或分析器上层类型为 `Widget`、`Key`、`RenderObject`，或 `LocalKey`、外层 `GlobalKey`、`List<Widget>`、`Iterable<Widget>`。保留标识和顺序。 |
| `input` | 1954 | 2401 | `S02 S03 G01 U04 W04` 或输入类型。核实命中、焦点、编辑或手势传递。 |
| `state` | 375 | 444 | 下列状态名。要求实际条件、受控值或转场证据。 |
| `environment` | 467 | 590 | `U06 F02 W07` 或环境类型。记录来源、覆盖优先级及变化信号。 |
| `time` | 1013 | 1372 | `A01 A02 A03 W03 M05 R05` 或时间类型外层名。要求实际时钟。 |
| `geometry` | 1687 | 2052 | 布局类型，或尺寸名的 `int`、`double`。记录约束、单位和实际几何。 |
| `appearance` | 4585 | 6570 | 样式候选、关联或组合目标、下述字段传递、表现类型或度量名称。核查优先值与适用性。 |
| `resource` | 138 | 175 | `S04 P01` 或资源类型外层名。检查资源包、加载、字体或解码帧。 |
| `infrastructure` | 482 | 621 | `F03 F04 F05 U07 S07 P04 R04 W11`。计入界面输入前需找到消费处。 |
| `opaque` | 126 | 248 | 未知或无效类型、`T`、`Object` 或 `dynamic`。保留替换和未解析值。 |
| `gate` | 1148 | 2405 | `bool`。核实真假、允许的空值和消费分支。 |
| `payload` | 1846 | 6357 | `String`、`int`、`double`、分析器枚举或外层 `Map`、`Set`、`List`、`Iterable`、`Future`、`Stream`。核实数据对内容、状态或计算的影响。 |

字段传递采用[名称匹配、声明字段匹配或原值转发](flutter-values.md)且到达关联或组合字段的情况。派生表达式仍需单独求值。表现类型含 [dart_input](../../tools/check/src/inventory/classification.rs) 的 54 种普通类型和 5 种状态相关类型及下列补充。16 个数值名要求 `double` 或 `int`。名称仅为线索。

| ID | 成员 |
| --- | --- |
| stateValue | `WidgetState`, `WidgetStateBorderSide`, `WidgetStateColor`, `WidgetStateMouseCursor`, `WidgetStateOutlinedBorder`, `WidgetStateProperty`, `WidgetStateTextStyle`, `WidgetStatesController` |
| input | `DragStartBehavior`, `FocusNode`, `FocusScopeNode`, `GestureRecognizer`, `GestureTapCallback`, `HitTestBehavior`, `KeyEvent`, `MaterialTapTargetSize`, `MouseCursor`, `PageController`, `ScrollBehavior`, `ScrollController`, `ScrollViewKeyboardDismissBehavior`, `TextEditingController`, `TextEditingValue`, `TextInputAction`, `TextInputFormatter`, `TextInputType`, `TextSelection` |
| state | `active`, `autofocus`, `checked`, `currentIndex`, `disabled`, `enabled`, `errorText`, `expanded`, `focused`, `groupValue`, `hovered`, `initialIndex`, `initiallyExpanded`, `isError`, `isExpanded`, `isSelected`, `loading`, `obscureText`, `obscured`, `pressed`, `readOnly`, `restorationId`, `selected`, `selectedIndex`, `tristate`, `visible` |
| environment | `Brightness`, `BuildContext`, `CupertinoThemeData`, `FlutterView`, `Locale`, `MediaQueryData`, `TargetPlatform`, `TextDirection`, `TextScaler`, `ThemeData`, `ViewConfiguration` |
| time | `Animation`, `AnimationController`, `AnimationStyle`, `Curve`, `CurvedAnimation`, `Duration`, `ScrollPhysics`, `Simulation`, `SpringDescription`, `TickerProvider` |
| geometry | `Alignment`, `AlignmentGeometry`, `Axis`, `AxisDirection`, `BoxConstraints`, `BoxFit`, `CrossAxisAlignment`, `EdgeInsets`, `EdgeInsetsDirectional`, `EdgeInsetsGeometry`, `FlexFit`, `MainAxisAlignment`, `MainAxisSize`, `Offset`, `RRect`, `Radius`, `Rect`, `ScrollCacheExtent`, `Size`, `SliverConstraints`, `SliverGeometry`, `StackFit`, `TextBaseline`, `VerticalDirection`, `VisualDensity`, `WrapAlignment`, `WrapCrossAlignment` |
| geometry (名称) | `aspectRatio`, `bottom`, `cacheExtent`, `flex`, `height`, `itemExtent`, `left`, `maxHeight`, `maxWidth`, `minHeight`, `minWidth`, `radius`, `right`, `runSpacing`, `spacing`, `top`, `width` |
| appearance (+) | `BorderDirectional`, `BorderSide`, `BorderStyle`, `BoxDecoration`, `BoxShadow`, `ButtonStyle`, `ColorScheme`, `FontFeature`, `InputDecoration`, `LinearGradient`, `MenuStyle`, `Paint`, `RadialGradient`, `Shader`, `Shadow`, `SweepGradient`, `WidgetStateColor` |
| resource | `AssetBundle`, `FontLoader`, `IconData`, `ImageConfiguration`, `ImageInfo`, `ImageProvider`, `ImageShader`, `ImageStream`, `ImageStreamCompleter` |

## 其余外层类型


前述问题还余 865 条，分布于 192 个外层类型。按下列互斥分类核实对应观测。

| ID | 行 | 类型 | 核查 |
| --- | --- | --- | --- |
| `themes` | 23 | `ActionIconThemeData`, `AppBarThemeData`, `BottomAppBarThemeData`, `ButtonBarThemeData`, `CapturedThemes`, `CardThemeData`, `DialogThemeData`, `InputDecorationThemeData`, `ListTileThemeData`, `PageTransitionsTheme`, `TabBarThemeData`, `Typography` | 选择与默认值 |
| `host` | 72 | `AndroidViewController`, `AppKitViewController`, `BaseWindowController`, `DialogWindowController`, `DialogWindowControllerDelegate`, `PlatformViewController`, `PlatformViewsRegistry`, `PopupWindowController`, `PopupWindowControllerDelegate`, `SatelliteWindowController`, `SatelliteWindowControllerDelegate`, `SensitiveContentHost`, `SystemUiOverlayStyle`, `TooltipWindowController`, `TooltipWindowControllerDelegate`, `UiKitViewController`, `WindowController`, `WindowControllerDelegate`, `WindowPositioner`, `WindowPositionerConstraintAdjustment`, `WindowingOwnerLinux`, `WindowingOwnerMacOS`, `WindowingOwnerWin32` | 宿主归属与能力 |
| `events` | 184 | `AutofillClient`, `ClipboardStatusNotifier`, `ContentInsertionConfiguration`, `ContextMenuButtonItem`, `ContextMenuButtonKind`, `DragEndDetails`, `DragStartDetails`, `DragUpdateDetails`, `EditableTextState`, `HitTestResult`, `Intent`, `LogicalKeyboardKey`, `MagnifierController`, `MenuSerializableShortcut`, `PointerDownEvent`, `PointerUpEvent`, `SearchController`, `SelectableRegionState`, `SelectionContainerDelegate`, `SelectionGeometry`, `SelectionListenerNotifier`, `SelectionPoint`, `SelectionRegistrar`, `SpellCheckConfiguration`, `SpellCheckResults`, `SpellCheckService`, `TextBoundary`, `TextMagnifierConfiguration`, `TextRange`, `TextSelectionControls`, `TextSelectionDelegate`, `TextSelectionGestureDetectorBuilderDelegate`, `TextSelectionToolbarAnchors`, `ToolbarOptions`, `UndoHistoryController`, `UndoHistoryValue` | 事件、选择或编辑结果 |
| `route` | 101 | `BackButtonDispatcher`, `CupertinoTabController`, `HeroController`, `MenuController`, `OverlayPortalController`, `RouteInformation`, `RouteInformationParser`, `RouteInformationProvider`, `RouteSettings`, `RouterConfig`, `RouterDelegate`, `TabController`, `TransitionDelegate` | 目标、栈和结果 |
| `geometry2` | 34 | `ChildVicinity`, `FloatingLabelAlignment`, `FlowDelegate`, `Matrix4`, `MultiChildLayoutDelegate`, `ParentData`, `RSuperellipse`, `RelativeRect`, `SingleChildLayoutDelegate`, `SliverGridDelegate`, `TableColumnWidth`, `ViewConstraints`, `ViewPadding` | 实测布局与变换 |
| `paint` | 135 | `AnimatedIconData`, `BackdropKey`, `ContainerLayer`, `CustomClipper`, `CustomPainter`, `EngineLayer`, `FragmentShader`, `GradientTransform`, `ImageFilterConfig`, `InputBorder`, `InteractiveInkFeatureFactory`, `LayerLink`, `LinearBorderEdge`, `MaterialInkController`, `NotchedShape`, `ParagraphStyle`, `Path`, `Picture`, `PictureRecorder`, `RangeSliderThumbShape`, `RangeSliderTickMarkShape`, `RangeSliderTrackShape`, `RangeSliderValueIndicatorShape`, `RenderEditablePainter`, `ScrollbarPainter`, `SliderComponentShape`, `SliderTickMarkShape`, `SliderTrackShape`, `SnapshotController`, `SnapshotPainter`, `TableBorder` | 内容、图层及绘制顺序 |
| `runtime` | 15 | `Allocator`, `DisposableBuildContext`, `MessageCodec`, `MethodChannel`, `StackTrace`, `WidgetsBinding` | 生命周期或传输 |
| `temporal` | 28 | `ChipAnimationStyle`, `FloatingActionButtonAnimator`, `FloatingHeaderSnapConfiguration`, `OverScrollHeaderStretchConfiguration`, `Tolerance` | 实际时间和限制 |
| `scroll` | 119 | `CarouselController`, `DraggableScrollableController`, `FixedExtentScrollController`, `ListWheelChildDelegate`, `ListWheelChildManager`, `PersistentHeaderShowOnScreenConfiguration`, `RenderSliverBoxChildManager`, `ScrollActivityDelegate`, `ScrollContext`, `ScrollDragController`, `ScrollMetrics`, `ScrollPosition`, `ScrollableDetails`, `ScrollableState`, `SliverChildDelegate`, `SliverOverlapAbsorberHandle`, `SliverPersistentHeaderDelegate`, `TabBarScrollController`, `TreeSliverController`, `TreeSliverIndentationType`, `TwoDimensionalChildDelegate`, `ViewportOffset` | 视口、缓存和位置 |
| `modeldata` | 83 | `CalendarDelegate`, `ChildType`, `DataTableSource`, `DateTime`, `DateTimeRange`, `InlineSpan`, `PlaceholderSpan`, `RangeLabels`, `RangeValues`, `TextSpan`, `TimeOfDay` | 数据替换和消费 |
| `dependencies` | 48 | `ChangeNotifier`, `ExpansibleController`, `Listenable`, `PageStorageBucket`, `RadioGroupRegistry`, `RestorationBucket`, `RestorationManager`, `ValueListenable`, `ValueNotifier` | 观测与恢复 |
| `asset` | 23 | `File`, `Float32List`, `Float64List`, `HTMLImageElement`, `Image`, `ImmutableBuffer`, `Int32List`, `Uint16List`, `Uint8List`, `Uri`, `WebImageInfo` | 资源解析与输入 |

## 未解析值与核查


主分类 `opaque` 的 126 项为 75 个参数、45 个字段与 6 个写入。移除最外层问号后有 66 个 `T`、52 个 `Object` 和 8 个 `dynamic`。含次要角色在内的 248 项均需检查实际类型或消费代码。以下按最后路径段核查 126 项。

| 名称 | 行 | 核查 |
| --- | --- | --- |
| `heroTag`, `groupId`, `id`, `tapRegionGroupId` | 25 | 重建间标识、相等性、冲突与复用 |
| `arguments`, `state`, `creationParams` | 13 | 路由载荷或平台视图编解码与接收端 |
| `inputDecorationTheme` | 5 | 实际构造的包装、数据、空值和无效输入 |
| `value`, `initialValue`, `initialSelection`, `initialOpenPanelValue`, `defaultValue` | 56 | 具体泛型、相等性、选择或恢复状态与用途 |
| `initialData`, `data`, `error`, `content`, `start`, `end` | 13 | 异步快照、项目结构、区间与显示分支 |
| `debugCreator`, `debugOwner`, `metaData`, `annotation` | 10 | 诊断上下文或应用命中与查询数据 |
| `notifier`, `layer`, `viewController` | 4 | 生命周期、通知、保留图层与外部视图归属 |

`inputDecorationTheme` 的可空对象参数应对照 `InputDecorationTheme` 和 `InputDecorationThemeData`。检查[日期](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker_theme.dart#L84)、[时间](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time_picker_theme.dart#L69)、[下拉主题](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_theme.dart#L38)和[下拉菜单](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L210)断言及[表单字段转交](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L125)。测试省略、空值、两种支持形式和无关对象。区分调试拒绝与后续类型转换或回退。

| 路径 | 来源 | 形式 | 范围 | 清单 | 问题 |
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

复核时按快照顺序逐标识一行，无表头。以制表符连接 `identity`、范围 ID、小写清单角色、理由代码和按优先级用逗号连接的问题 ID。按 UTF-8 编码，每行以 LF 结尾。SHA-256 为 `cff5d6b8dd0a320d524e12d4c4c755c9c9ac0cf55e4dec258f1b3de9dad0efc6`。依[清单指南](platform-inventory.md)将完整行证据留在本地。
