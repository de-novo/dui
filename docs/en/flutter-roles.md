English | [简体中文](../zh-CN/flutter-roles.md) | [한국어](../ko/flutter-roles.md)

# Flutter declaration roles

[Framework consumers](flutter-consumers.md) · [Other callers](flutter-sample-uses.md) · [Open input checks](flutter-use-gaps.md)

At [e3d68e46b](https://github.com/de-novo/dui/tree/e3d68e46b60524d0e8c4a924b296f3079bc37d5f), each of the [47,664 source identities](flutter-audit.md) gets a [source area](flutter-areas.md), an inventory decision, a primary review question, secondary questions and a separate [availability check](flutter-index.md). The review questions identify evidence to collect. They leave current support, applicability and runtime results open.

## Inventory decisions

Apply the Flutter arms of [classification.rs](../../tools/check/src/inventory/classification.rs) in order to the original source records. The counts below are a static cross-check. No build or checker execution was performed. Keep the reader’s declared type for this pass, even when the analyzer later provides more information.

| Role | Reason | Records |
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

The 20,698 `unclassified` rows span callbacks, inherited arguments, computations, readback and other inputs. Also keep the 8,109 `alias` rows. An initializing formal can change an on-screen field. The [style cross-check](flutter-style-gaps.md) covers the 1,672 `style` decisions and the 23 exported candidates without an exact registered spelling.

## Reconstruct an individual decision

1. Match the reader digest first. Use `identity` with file, line and column. Retain the kind, enclosing declaration, effective type, setter parameter, exported namespace, deprecation, access restrictions, import conditions and [argument path](flutter-values.md). For an inherited member record both the declaring and receiving types.
2. Use the [file table](flutter-areas.md) to choose a question about observable behavior. Use the tables below for the evidence needed from the declaration. A result qualified only by name or area is a search lead. Check the actual body and consumer before accepting a screen effect.
3. Count by first question only. Retain all matching questions for follow-up. There are 38,910 single, 7,703 double, 998 triple and 53 four-way records. The 8,754 with several questions still count once.
4. Verify visibility separately. 46,852 rows have an exported declaration or owner. Of the 812 others, 636 are declarations and 176 are constructor arguments. An absent export blocks a general public-API claim. It may still explain a value inside the framework.

## Declarations, domains and executable members

Apply the following rows first, stopping at the first match. Use resolved types without the outer nullable suffix. Preserve the original suffix as a separate condition.

| ID | First | Selection and evidence |
| --- | --- | --- |
| `scope` | 80 | `X00` only. Keep the row to reproduce the snapshot. |
| `owner` | 2338 | `dart-class`. Check class, mixin, enum or extension type and access. |
| `ctor` | 2131 | `dart-constructor`. Resolve factory, redirect, allowed arguments and actual object. |
| `alias` | 344 | `dart-alias`. Preserve source spelling and expanded signature. |
| `enum` | 910 | `dart-enum-value`. Check owner, revision, access and effective subset. |
| `icon` | 10147 | Inventory value of type `IconData`. Preserve family, package, code point and direction. |
| `keycode` | 713 | Inventory value of type `LogicalKeyboardKey` or `PhysicalKeyboardKey`. Track actual event use. |
| `constant` | 924 | Other inventory values. Trace selection and supplied units before treating as a property value. |
| `read` | 2983 | Getter including top level. Capture identity, state and time of read. |
| `build` | 341 | Method or function returning `Widget`. Verify execution, returned slot and mounted subtree. |
| `effect` | 2769 | Method or function returning `void` or `Future<void>`. Check invocation, side effects and cancellation. |
| `compute` | 4102 | Other methods and functions. Record arguments, return, exceptions and any state changes. |

## Value and behavior questions


The remaining 19,882 are 12,398 constructor parameters, 6,832 fields, 563 member setters, 87 variables and 2 library setters. Use the setter’s sole argument type. For each row record all matches below in order. Types match the full resolved name unless the outer name is specified. File codes refer only to [source areas](flutter-areas.md). `Builder` and callback here refer to a callable value.

| ID | First | All | Selection and evidence |
| --- | --- | --- | --- |
| `semantics` | 894 | 894 | `U05 S01 W02`, path containing `semantics` or `accessibility` ignoring case, or type starting with `Semantics` or `Accessibility`. Confirm exposure in the semantic tree. |
| `stateValue` | 407 | 407 | State type set below, outer name. Resolve the effective value against the complete active set. |
| `builder` | 280 | 280 | Function returning `Widget` or `Widget?`. Capture slot, null and construction conditions. |
| `callback` | 1566 | 1977 | All callable values. Trace presence, payload, delivery and consequences, including returned data. |
| `composition` | 2049 | 2082 | Type or analyzer supertype `Widget`, `Key`, `RenderObject`, or `LocalKey`, outer `GlobalKey`, `List<Widget>` or `Iterable<Widget>`. Keep identity and order. |
| `input` | 1954 | 2401 | `S02 S03 G01 U04 W04` or the input type set. Verify hit, focus, editing or gesture delivery. |
| `state` | 375 | 444 | State label set below. Require an actual guard, controlled value or transition. |
| `environment` | 467 | 590 | `U06 F02 W07` or environment type. Record source, override precedence and change signal. |
| `time` | 1013 | 1372 | `A01 A02 A03 W03 M05 R05` or time type, outer name. Require the effective clock. |
| `geometry` | 1687 | 2052 | Layout type or `int` or `double` with a dimension label. Record constraints, units and resolved geometry. |
| `appearance` | 4585 | 6570 | Style candidate, linked or bundled target, eligible field transfer below, presentation type or measured numeric label. Resolve winning value and applicability. |
| `resource` | 138 | 175 | `S04 P01` or resource type, outer name. Check bundle, loading, font or decoded frame. |
| `infrastructure` | 482 | 621 | `F03 F04 F05 U07 S07 P04 R04 W11`. Require a screen consumer before promotion. |
| `opaque` | 126 | 248 | Unknown or invalid type, `T`, `Object` or `dynamic`. Preserve substitution and unresolved value. |
| `gate` | 1148 | 2405 | `bool`. Check both values, null where allowed and the consumer’s branch. |
| `payload` | 1846 | 6357 | `String`, `int`, `double`, analyzer enum or outer `Map`, `Set`, `List`, `Iterable`, `Future` or `Stream`. Determine how data affects content, state or computation. |

For field transfer use a [label match, declaring-field match or unchanged forwarding](flutter-values.md) with a reached linked or bundled field. A derived expression still needs its own value. The appearance type set includes the 54 ordinary and 5 state-dependent types in [dart_input](../../tools/check/src/inventory/classification.rs) plus the additions below. Its 16 numeric labels require `double` or `int`. Use a label only as a cue.

| ID | Members |
| --- | --- |
| stateValue | `WidgetState`, `WidgetStateBorderSide`, `WidgetStateColor`, `WidgetStateMouseCursor`, `WidgetStateOutlinedBorder`, `WidgetStateProperty`, `WidgetStateTextStyle`, `WidgetStatesController` |
| input | `DragStartBehavior`, `FocusNode`, `FocusScopeNode`, `GestureRecognizer`, `GestureTapCallback`, `HitTestBehavior`, `KeyEvent`, `MaterialTapTargetSize`, `MouseCursor`, `PageController`, `ScrollBehavior`, `ScrollController`, `ScrollViewKeyboardDismissBehavior`, `TextEditingController`, `TextEditingValue`, `TextInputAction`, `TextInputFormatter`, `TextInputType`, `TextSelection` |
| state | `active`, `autofocus`, `checked`, `currentIndex`, `disabled`, `enabled`, `errorText`, `expanded`, `focused`, `groupValue`, `hovered`, `initialIndex`, `initiallyExpanded`, `isError`, `isExpanded`, `isSelected`, `loading`, `obscureText`, `obscured`, `pressed`, `readOnly`, `restorationId`, `selected`, `selectedIndex`, `tristate`, `visible` |
| environment | `Brightness`, `BuildContext`, `CupertinoThemeData`, `FlutterView`, `Locale`, `MediaQueryData`, `TargetPlatform`, `TextDirection`, `TextScaler`, `ThemeData`, `ViewConfiguration` |
| time | `Animation`, `AnimationController`, `AnimationStyle`, `Curve`, `CurvedAnimation`, `Duration`, `ScrollPhysics`, `Simulation`, `SpringDescription`, `TickerProvider` |
| geometry | `Alignment`, `AlignmentGeometry`, `Axis`, `AxisDirection`, `BoxConstraints`, `BoxFit`, `CrossAxisAlignment`, `EdgeInsets`, `EdgeInsetsDirectional`, `EdgeInsetsGeometry`, `FlexFit`, `MainAxisAlignment`, `MainAxisSize`, `Offset`, `RRect`, `Radius`, `Rect`, `ScrollCacheExtent`, `Size`, `SliverConstraints`, `SliverGeometry`, `StackFit`, `TextBaseline`, `VerticalDirection`, `VisualDensity`, `WrapAlignment`, `WrapCrossAlignment` |
| geometry (label) | `aspectRatio`, `bottom`, `cacheExtent`, `flex`, `height`, `itemExtent`, `left`, `maxHeight`, `maxWidth`, `minHeight`, `minWidth`, `radius`, `right`, `runSpacing`, `spacing`, `top`, `width` |
| appearance (+) | `BorderDirectional`, `BorderSide`, `BorderStyle`, `BoxDecoration`, `BoxShadow`, `ButtonStyle`, `ColorScheme`, `FontFeature`, `InputDecoration`, `LinearGradient`, `MenuStyle`, `Paint`, `RadialGradient`, `Shader`, `Shadow`, `SweepGradient`, `WidgetStateColor` |
| resource | `AssetBundle`, `FontLoader`, `IconData`, `ImageConfiguration`, `ImageInfo`, `ImageProvider`, `ImageShader`, `ImageStream`, `ImageStreamCompleter` |

## Remaining outer types


The preceding questions leave 865 rows across 192 outer types. Apply the following disjoint assignments. Each needs the corresponding observation.

| ID | Rows | Types | Check |
| --- | --- | --- | --- |
| `themes` | 23 | `ActionIconThemeData`, `AppBarThemeData`, `BottomAppBarThemeData`, `ButtonBarThemeData`, `CapturedThemes`, `CardThemeData`, `DialogThemeData`, `InputDecorationThemeData`, `ListTileThemeData`, `PageTransitionsTheme`, `TabBarThemeData`, `Typography` | Selection and defaults |
| `host` | 72 | `AndroidViewController`, `AppKitViewController`, `BaseWindowController`, `DialogWindowController`, `DialogWindowControllerDelegate`, `PlatformViewController`, `PlatformViewsRegistry`, `PopupWindowController`, `PopupWindowControllerDelegate`, `SatelliteWindowController`, `SatelliteWindowControllerDelegate`, `SensitiveContentHost`, `SystemUiOverlayStyle`, `TooltipWindowController`, `TooltipWindowControllerDelegate`, `UiKitViewController`, `WindowController`, `WindowControllerDelegate`, `WindowPositioner`, `WindowPositionerConstraintAdjustment`, `WindowingOwnerLinux`, `WindowingOwnerMacOS`, `WindowingOwnerWin32` | Host ownership and capability |
| `events` | 184 | `AutofillClient`, `ClipboardStatusNotifier`, `ContentInsertionConfiguration`, `ContextMenuButtonItem`, `ContextMenuButtonKind`, `DragEndDetails`, `DragStartDetails`, `DragUpdateDetails`, `EditableTextState`, `HitTestResult`, `Intent`, `LogicalKeyboardKey`, `MagnifierController`, `MenuSerializableShortcut`, `PointerDownEvent`, `PointerUpEvent`, `SearchController`, `SelectableRegionState`, `SelectionContainerDelegate`, `SelectionGeometry`, `SelectionListenerNotifier`, `SelectionPoint`, `SelectionRegistrar`, `SpellCheckConfiguration`, `SpellCheckResults`, `SpellCheckService`, `TextBoundary`, `TextMagnifierConfiguration`, `TextRange`, `TextSelectionControls`, `TextSelectionDelegate`, `TextSelectionGestureDetectorBuilderDelegate`, `TextSelectionToolbarAnchors`, `ToolbarOptions`, `UndoHistoryController`, `UndoHistoryValue` | Event, selection or edit outcome |
| `route` | 101 | `BackButtonDispatcher`, `CupertinoTabController`, `HeroController`, `MenuController`, `OverlayPortalController`, `RouteInformation`, `RouteInformationParser`, `RouteInformationProvider`, `RouteSettings`, `RouterConfig`, `RouterDelegate`, `TabController`, `TransitionDelegate` | Destination, stack and result |
| `geometry2` | 34 | `ChildVicinity`, `FloatingLabelAlignment`, `FlowDelegate`, `Matrix4`, `MultiChildLayoutDelegate`, `ParentData`, `RSuperellipse`, `RelativeRect`, `SingleChildLayoutDelegate`, `SliverGridDelegate`, `TableColumnWidth`, `ViewConstraints`, `ViewPadding` | Measured layout and transform |
| `paint` | 135 | `AnimatedIconData`, `BackdropKey`, `ContainerLayer`, `CustomClipper`, `CustomPainter`, `EngineLayer`, `FragmentShader`, `GradientTransform`, `ImageFilterConfig`, `InputBorder`, `InteractiveInkFeatureFactory`, `LayerLink`, `LinearBorderEdge`, `MaterialInkController`, `NotchedShape`, `ParagraphStyle`, `Path`, `Picture`, `PictureRecorder`, `RangeSliderThumbShape`, `RangeSliderTickMarkShape`, `RangeSliderTrackShape`, `RangeSliderValueIndicatorShape`, `RenderEditablePainter`, `ScrollbarPainter`, `SliderComponentShape`, `SliderTickMarkShape`, `SliderTrackShape`, `SnapshotController`, `SnapshotPainter`, `TableBorder` | Content, layer and paint order |
| `runtime` | 15 | `Allocator`, `DisposableBuildContext`, `MessageCodec`, `MethodChannel`, `StackTrace`, `WidgetsBinding` | Lifecycle or transport |
| `temporal` | 28 | `ChipAnimationStyle`, `FloatingActionButtonAnimator`, `FloatingHeaderSnapConfiguration`, `OverScrollHeaderStretchConfiguration`, `Tolerance` | Effective elapsed time and limits |
| `scroll` | 119 | `CarouselController`, `DraggableScrollableController`, `FixedExtentScrollController`, `ListWheelChildDelegate`, `ListWheelChildManager`, `PersistentHeaderShowOnScreenConfiguration`, `RenderSliverBoxChildManager`, `ScrollActivityDelegate`, `ScrollContext`, `ScrollDragController`, `ScrollMetrics`, `ScrollPosition`, `ScrollableDetails`, `ScrollableState`, `SliverChildDelegate`, `SliverOverlapAbsorberHandle`, `SliverPersistentHeaderDelegate`, `TabBarScrollController`, `TreeSliverController`, `TreeSliverIndentationType`, `TwoDimensionalChildDelegate`, `ViewportOffset` | Viewport, cache and position |
| `modeldata` | 83 | `CalendarDelegate`, `ChildType`, `DataTableSource`, `DateTime`, `DateTimeRange`, `InlineSpan`, `PlaceholderSpan`, `RangeLabels`, `RangeValues`, `TextSpan`, `TimeOfDay` | Data substitution and consumption |
| `dependencies` | 48 | `ChangeNotifier`, `ExpansibleController`, `Listenable`, `PageStorageBucket`, `RadioGroupRegistry`, `RestorationBucket`, `RestorationManager`, `ValueListenable`, `ValueNotifier` | Observation and restoration |
| `asset` | 23 | `File`, `Float32List`, `Float64List`, `HTMLImageElement`, `Image`, `ImmutableBuffer`, `Int32List`, `Uint16List`, `Uint8List`, `Uri`, `WebImageInfo` | Resource resolution and payload |

## Unresolved values and checks


The 126 primary `opaque` rows are 75 parameters, 45 fields and 6 setters. Their declared types reduce to 66 `T`, 52 `Object` and 8 `dynamic` after removing the outer question mark. The 248 matches including secondary roles all require checking the actual type or the code consuming the value. Review the 126 by exact final segment below.

| Label | Rows | Check |
| --- | --- | --- |
| `heroTag`, `groupId`, `id`, `tapRegionGroupId` | 25 | Identity, equality, collision and reuse across rebuilds |
| `arguments`, `state`, `creationParams` | 13 | Route payload or platform view codec and receiver |
| `inputDecorationTheme` | 5 | Wrapper, data, null or invalid input at the actual constructor |
| `value`, `initialValue`, `initialSelection`, `initialOpenPanelValue`, `defaultValue` | 56 | Concrete generic type, equality, selected or restored state and actual use |
| `initialData`, `data`, `error`, `content`, `start`, `end` | 13 | Async snapshot, item schema, interval and display branch |
| `debugCreator`, `debugOwner`, `metaData`, `annotation` | 10 | Diagnostic context or application-defined hit and lookup data |
| `notifier`, `layer`, `viewController` | 4 | Lifecycle, notification, retained layer and external view ownership |

For `inputDecorationTheme` compare the nullable object argument against `InputDecorationTheme` and `InputDecorationThemeData`. Inspect [date](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker_theme.dart#L84), [time](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time_picker_theme.dart#L69), [dropdown theme](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_theme.dart#L38) and [dropdown](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L210) assertions, plus the [form field handoff](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L125). Try missing, null, both supported forms and an unrelated object. Separate debug rejection from a later cast or fallback.

| Path | Source | Form | Area | Inventory | Questions |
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

To compare a repeat review, use snapshot row order, one line per identity, no header. Join `identity`, area ID, lowercase inventory role, reason and comma-separated question IDs in priority order with tabs. Hash UTF-8 with LF after each line. SHA-256 is `cff5d6b8dd0a320d524e12d4c4c755c9c9ac0cf55e4dec258f1b3de9dad0efc6`. Preserve the full row evidence locally as required by the [inventory guide](platform-inventory.md).
