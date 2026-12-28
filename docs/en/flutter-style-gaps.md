English | [简体中文](../zh-CN/flutter-style-gaps.md) | [한국어](../ko/flutter-style-gaps.md)

# Flutter style candidates and missing paths

[Inspect both sides of each key](flutter-registry-access.md) · [Look up every candidate](flutter-registry-fields.md)

[All 23 source paths and test references](flutter-missing-paths.md) · [Effects, conditions and model decisions](flutter-missing-effects.md)

At [e3d68e46b](https://github.com/de-novo/dui/tree/e3d68e46b60524d0e8c4a924b296f3079bc37d5f) the [declaration review](flutter-roles.md) finds 1,672 style candidates and 23 public declarations without an exact [matrix](../../rules/support-matrix.v1.json) path. This compares names and source destinations. Determine applicability, conversion and visible output separately.

An earlier summary reported 3,269 style inputs, with 656 complete, 2,612 partial and 1 missing catalog entry. Only the arithmetic can be checked. Its row IDs, revision and definition of completion are unavailable. The missing identity remains unknown. Do not subtract these populations or assign that one entry to the list below.


## Selection and documentation


Read nonstatic fields and setters using [dart_input](https://github.com/de-novo/dui/blob/e3d68e46b60524d0e8c4a924b296f3079bc37d5f/tools/check/src/inventory/classification.rs#L269). Take the reader’s type with trailing question marks removed, preserving nested ones. Restrict to `material`, `cupertino`, `widgets`, `painting` and `rendering`. The first rule also includes `dart:ui`. Apply in order.

| Match | Rows | Exact names |
| --- | --- | --- |
| Type | 1,464 | `Alignment`, `AlignmentGeometry`, `AxisDirection`, `BlendMode`, `Border`, `BorderRadius`, `BorderRadiusGeometry`, `BorderSide`, `BoxBorder`, `BoxConstraints`, `BoxFit`, `BoxShape`, `Clip`, `Color`, `ColorFilter`, `ColorScheme`, `CrossAxisAlignment`, `CupertinoDynamicColor`, `Decoration`, `DecorationImage`, `EdgeInsets`, `EdgeInsetsDirectional`, `EdgeInsetsGeometry`, `FilterQuality`, `FlexFit`, `FontStyle`, `FontWeight`, `Gradient`, `IconThemeData`, `ImageFilter`, `ImageRepeat`, `MainAxisAlignment`, `MainAxisSize`, `MaskFilter`, `MaterialAccentColor`, `MaterialColor`, `OutlinedBorder`, `PaintingStyle`, `ShapeBorder`, `StackFit`, `StrokeCap`, `StrokeJoin`, `StrutStyle`, `TextAlign`, `TextBaseline`, `TextDecoration`, `TextHeightBehavior`, `TextOverflow`, `TextStyle`, `TextTheme`, `TileMode`, `VerticalDirection`, `WrapAlignment`, `WrapCrossAlignment` |
| State type | 107 | `WidgetStateProperty<BorderSide?>`, `WidgetStateProperty<Color?>`, `WidgetStateProperty<EdgeInsetsGeometry?>`, `WidgetStateProperty<OutlinedBorder?>`, `WidgetStateProperty<TextStyle?>` |
| `int` or `double` member | 101 | `borderWidth`, `crossAxisSpacing`, `disabledElevation`, `elevation`, `focusElevation`, `fontSize`, `highlightElevation`, `hoverElevation`, `iconSize`, `indicatorWeight`, `letterSpacing`, `mainAxisSpacing`, `runSpacing`, `strokeAlign`, `strokeWidth`, `wordSpacing` |

Use [catalog scope](../../scripts/platforms/catalog.py) and [join keys](../../tools/check/src/inventory/join.rs) on the pinned [index](flutter-index.md). For members, use the full path and kind `16`. A paired getter and setter from one file can share a key. Competing definitions remain ambiguous. There are 1,670 spellings and 1,666 unambiguous document matches. In this subset only, the latter coincide with the export check.

For reconciliation only, `widgets.RawWebImage.fit` and `widgets.RawWebImage.alignment` each cover two definitions, for 4 ambiguous rows. `widgets.RenderWebImage.fit` and `widgets.RenderWebImage.alignment` account for 2 absent entries. All 6 are outside the public mobile set.


## Two directions of the comparison

| Candidate | `linked` | `bundle` | `noWrites` | `unconverted` | No key | Total |
| --- | --- | --- | --- | --- | --- | --- |
| Selected field | 1,373 | 47 | 30 | 92 | 0 | 1,542 |
| Setter sharing the selected getter’s path | 78 | 3 | 8 | 12 | 0 | 101 |
| Outside the keys | 0 | 0 | 0 | 0 | 29 | 29 |
| Total | 1,451 | 50 | 38 | 104 | 29 | 1,672 |

Use the [declaration path rules](flutter-declarations.md). A getter can resolve a read even when a setter’s mutating effect is unknown. In reverse, 3,740 receiver spellings include 1,542 selected fields, 101 getter paths, 2 additional inherited `color` spellings on `CircularProgressIndicator` and `LinearProgressIndicator`, and 2,095 others.

The 3,678 unique targets split into 1,542 style candidates, 1,457 `dart-member-effect-not-reviewed`, 655 `screen-effect-not-reviewed`, 23 targets outside the reader snapshot behind 55 paths, and 1 `BaselineOffset` representation field sharing the type’s location. Reopen the two unreviewed groups for actual consumers even if a matrix entry already exists.


## Public paths to investigate


These are 22 fields and 1 setter. Each row links the declaration and the comparison to make. All outcomes require evidence. A path can be tracked by another mechanism, irrelevant to the chosen state or unsupported at just one step.

| ID | Declaration | Type | Role |
| --- | --- | --- | --- |
| H01 | [`dart:ui.Paint.maskFilter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1589) | `MaskFilter?` | `appearance` |
| H02 | [`dart:ui.SystemColor.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1722) | `Color?` | `environment`, `appearance` |
| H03 | [`cupertino.CupertinoTextField.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L752) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`material.DropdownMenu.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L695) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`material.SearchBar.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1588) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`material.TextField.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L694) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`widgets.EditableText.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L1761) | `EdgeInsets` | `geometry`, `appearance` |
| H04 | [`material.ColorScheme.onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L840) | `Color` | `appearance` |
| H04 | [`material.ColorScheme.onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L889) | `Color` | `appearance` |
| H04 | [`material.ColorScheme.onError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L992) | `Color` | `appearance` |
| H04 | [`material.ColorScheme.onSurface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1017) | `Color` | `appearance` |
| H05 | [`material.PredictiveBackPageTransitionsBuilder.fallbackColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L56) | `Color?` | `time`, `appearance` |
| H05 | [`material.PredictiveBackFullscreenPageTransitionsBuilder.fallbackColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L139) | `Color?` | `time`, `appearance` |
| H06 | [`material.ScaffoldPrelayoutGeometry.minInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L729) | `EdgeInsets` | `geometry`, `appearance` |
| H06 | [`material.ScaffoldPrelayoutGeometry.minViewPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L739) | `EdgeInsets` | `geometry`, `appearance` |
| H06 | [`widgets.MediaQueryData.viewInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L506) | `EdgeInsets` | `environment`, `geometry`, `appearance` |
| H07 | [`rendering.RenderEditable.floatingCursorAddedMargin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1187) | `EdgeInsets` | `geometry`, `appearance` |
| H08 | [`rendering.ViewConfiguration.logicalConstraints`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L53) | `BoxConstraints` | `geometry`, `appearance` |
| H08 | [`rendering.ViewConfiguration.physicalConstraints`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L60) | `BoxConstraints` | `geometry`, `appearance` |
| H09 | [`widgets.InteractiveViewer.boundaryMargin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L189) | `EdgeInsets` | `input`, `geometry`, `appearance` |
| H10 | [`widgets.MediaQueryData.systemGestureInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L578) | `EdgeInsets` | `environment`, `geometry`, `appearance` |
| H11 | [`widgets.MediaQueryData.displayCornerRadii`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L850) | `BorderRadius?` | `environment`, `appearance` |
| H12 | [`widgets.SemanticsDebugger.labelStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L38) | `TextStyle` | `semantics`, `appearance` |

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| H01 | [Mask](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1589) absent, blur, clear to null | Read back style and sigma with float precision, then compare mask edges apart from image filtering. <a id="case-h01"></a> |
| H02 | [System color](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1722) with and without platform value | Keep the case-sensitive name and `isSupported`. A null platform result needs the caller’s fallback evidence. <a id="case-h02"></a> |
| H03 | [Focused editor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4633) with each wrapper, default 20 per edge, 0 and asymmetric edges, with and without an enclosing scrollable | Follow `scrollPadding` to the caret reveal rectangle. Account for handle size increasing bottom space. Check ancestor offset separately from field layout. <a id="case-h03"></a> |
| H04 | [Four foreground roles](https://github.com/de-novo/dui/blob/e3d68e46b60524d0e8c4a924b296f3079bc37d5f/rules/controls/flutter.v1.json#L69), light, dark and explicit scheme overriding one field per trial | Trace the selected consumer and final paint. Existing control tokens can supply defaults. Verify custom values and disabled-state resolution separately. <a id="case-h04"></a> |
| H05 | [Back gesture](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L95) versus programmatic pop with a distinctive fallback color | Check fallback background on fade forwards and [fullscreen zoom](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L171), then compare gesture in progress. Keep Android gesture delivery unconfirmed. <a id="case-h05"></a> |
| H06 | [Scaffold](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L3217) with bottom view padding 24, bottom view inset 0 then 300, resizing on and off | With resizing expect `minInsets.bottom` and `minViewPadding.bottom` pairs (0,24) then (300,0). Without it expect (0,24) both times. Check actual floating action placement. <a id="case-h06"></a> |

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| H07 | [Floating cursor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L2456), move past each edge with default LTRB (4,4,4,5), then 0 | Check clamping against the smaller of text and box extents, subtract preferred line height at bottom. Compare editing behavior separately. <a id="case-h07"></a> |
| H08 | [Surface](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L41) defaults, then tight 1,080 × 2,400 physical at ratio 3 | Compare default 0 at ratio 1 with logical 360 × 800 via `fromView`. Check physical clamping after multiplication. <a id="case-h08"></a> |
| H09 | [Pan boundary](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L517), 0, finite, all infinite and one infinite edge | Record inflated child bounds and transform. Expect debug rejection of the one-edge case. Check all-infinite behavior without assuming a general infinite box. <a id="case-h09"></a> |
| H10 | [System gesture edges](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L314), left 0 then 36 physical at ratio 3, preserve other insets | Check logical 0 then 12 on a subscriber and any explicit consumer. Device verification is needed for OS gesture priority. <a id="case-h10"></a> |
| H11 | [View radii](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L361), null, 0, unequal corners at ratio 2 | Distinguish unknown and square, halve supplied physical radii, inspect the [predictive transition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L531) fallback. <a id="case-h11"></a> |
| H12 | [Debugger](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L29) off, on with default black size 10 height 0.8, then custom style | Compare the overlay text only. Keep application styles and semantic label content distinct. <a id="case-h12"></a> |

H03 forwarding points are [CupertinoTextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1621), [DropdownMenu](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L1317), [SearchBar](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1826) and [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1737). Check the [scroll contract](https://api.flutter.dev/flutter/material/TextField/scrollPadding.html), [view insets](https://api.flutter.dev/flutter/widgets/MediaQueryData/viewInsets.html) and [boundary contract](https://api.flutter.dev/flutter/widgets/InteractiveViewer/boundaryMargin.html) against the pinned sources before changing a verdict.
