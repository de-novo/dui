English | [简体中文](../zh-CN/flutter-layout.md) | [한국어](../ko/flutter-layout.md)

# Flutter layout evidence

Use the [3.50.4 snapshot](flutter-audit.md) and the DUI rules at [568638c37](https://github.com/de-novo/dui/tree/568638c37e5da9134dac06fdca498568f943c645). Compare parent constraints, the size returned by the child and the offset assigned by the parent in that order. Keep paint, hit and semantic bounds distinct. Pair this with [scroll geometry](flutter-scroll.md), [text metrics](flutter-text.md) and [official layout guidance](https://docs.flutter.dev/ui/layout/constraints). Numeric cases are derived expectations for future checks. No measurements were made here.

## Which paths describe layout

For [W16–W31](flutter-widget-scenarios.md), count each constructor argument and each receiver spelling separately. Direct means the path names that concrete widget. The columns after paths partition direct spellings by [matrix result](flutter-declarations.md). The final column counts additional widget and ancestor-path pairs. Require the receiver to be a resolved base and the inherited member to resolve to the identical declaration with the same access mode.

| ID | Types | Constructors | Arguments | With paths | Paths | Destination | Reason | Other | Inherited pairs |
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

Of 56 additional pairs, 34 have a destination. They reuse 30 existing ancestor spellings across 8 widgets. `Row` and `Column` each contribute 9, `Center` 3, `Expanded` 2, `ListView` and `GridView` 9 each, `CustomScrollView` 8 and `NestedScrollViewViewport` 7. Of 97 types, 71 have direct paths, 6 more have only ancestor candidates and 20 have neither. An ancestor match suggests a normalization to check. The shipping producer must still show which receiver it emits.

By [argument flow](flutter-values.md), the 980 occurrences give 257 label matches, 85 declaring-field matches, 19 simple transfers, 12 derived transfers, 604 other fields and 3 other uses. The last 3 are `textDirection`, `start` and `end` in [`Positioned.directional`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4992). Inspect the directional branch before deciding which physical sides receive a value. A same-name path or a transfer never proves end-to-end support.

## View and environment

The 27 [`MediaQueryData` inputs](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L205) describe an explicit construction. [`fromView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L303) uses view and platform facts. Preserve the real override chain. Convert physical lengths to logical values once with the source pixel ratio. Keep the original units and the reference view. A missing ratio cannot silently become 1.

| Input | Local or inherited default | Check |
| --- | --- | --- |
| `size`, `devicePixelRatio` | `Size.zero`, `1.0` | Compare window, view and local size. |
| `padding`, `viewInsets`, `systemGestureInsets`, `viewPadding` | `EdgeInsets.zero` | Record system UI, keyboard, gesture reserve and consumed sides separately. |
| `textScaleFactor`, `textScaler` | `1.0`, `_kUnspecifiedTextScaler` | Keep legacy input and effective scale function distinct. |
| `platformBrightness`, `navigationMode` | `Brightness.light`, `NavigationMode.traditional` | Vary brightness and navigation independently. |
| `alwaysUse24HourFormat`, `accessibleNavigation`, `invertColors`, `highContrast`, `onOffSwitchLabels`, `disableAnimations`, `reduceMotion`, `boldText`, `supportsAnnounce`, `supportsShowingSystemContextMenu` | `false` | Test the consuming widget and its fallback for each switch. |
| `gestureSettings`, `displayFeatures` | `const DeviceGestureSettings(touchSlop: kTouchSlop)`, `const <ui.DisplayFeature>[]` | Record touch slop, hinge or fold and selected pane. |
| `lineHeightScaleFactorOverride`, `letterSpacingOverride`, `wordSpacingOverride`, `paragraphSpacingOverride`, `displayCornerRadii` | `null` | Distinguish no override, explicit zero and a supplied value. |

[`SafeArea`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/safe_area.dart#L112) enables all sides, starts with zero minima and normally uses padding. Each side takes the larger of its enabled padding or zero and the supplied minimum. `maintainBottomViewPadding` switches the source of the bottom value. Check the descendant media query after consuming padding. `SliverSafeArea` has no such bottom switch.

## Box and placement decisions

The [box constructor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L100) defaults both minima to 0 and both maxima to positive infinity. For each axis require ordered nonnegative endpoints and an actual finite child size. Use [debug validation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L548) to distinguish a valid unbounded offer from a forced infinite result. Equal endpoints are tight, a zero minimum is loose. Both descriptions can apply at 0.

| Type | Values |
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

- [`Row`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5713) and [`Column`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5905) fix the axis of `Flex`. Defaults are `start`, `max`, `center`, `down` and spacing 0. Resolve text direction when needed. [`Flexible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5948) defaults to flex 1 and loose fit. [`Expanded`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6039) fixes tight fit. Inspect [non-flex constraints](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L873), [unbounded diagnostics](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1103) and [space allocation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1197) separately.
- [`Stack`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4762) uses `AlignmentDirectional.topStart`, `StackFit.loose` and `Clip.hardEdge` by default. [Size the stack](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/stack.dart#L622) from the applicable non-positioned children or parent bounds, then check [positioned offsets](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/stack.dart#L539). Separate geometric overflow from a shadow that paints outside its child.
- [`Wrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6098) starts horizontal with zero item and run spacing. Evaluate the available line width after padding. [`Align`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2493) defaults to center. Its size factors multiply the child's size. A [fractional box](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3268) uses available space for the child's constraints. Keep those bases distinct.
- [`FittedBox`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2122) uses `contain`, center and no clip. Compare the [source and destination rectangles](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_fit.dart#L146) before handling alignment and clipping. Transforming paint can leave the parent layout unchanged.

## Numerical checks

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| G01 | `1080 × 2400` physical, ratio 3. Change to ratio 2 at fixed physical size. | Logical `360 × 800` then `540 × 1200`. Repeat holding logical size fixed. Compare layout separately from pixel rounding. <a id="case-g01"></a> |
| G02 | Bottom padding 0, view padding 24, minimum 8. Toggle bottom preservation, then disable the side. | Expect 8, 24 and 8. Check nested padding with all overrides removed. <a id="case-g02"></a> |
| G03 | Parent width `[80, 160]`, request 20, 100 and 220 with a constrained box. | Widths 80, 100 and 160. Repeat with an unbounded maximum and a limited box. Check whether the limit applies only on the open axis. <a id="case-g03"></a> |
| G04 | `Row` width 300, fixed child 60, two gaps of 12 and tight flex 1 and 2. | Remaining 216 gives 72 and 144. Switch the last to loose and let it choose 100. Track the 44 leftover units by alignment. <a id="case-g04"></a> |
| G05 | Use a nonzero flex child under an unbounded main axis. | In debug, expect failure for `max` or tight fit. Retest `min` with loose fit and check actual finite children. <a id="case-g05"></a> |
| G06 | `Stack` width 240 with `start = 20` and `end = 30`, no width on the child. Reverse direction. | Child width 190. Left is 20 in `ltr` and 30 in `rtl`. Supplying width as well is a negative case. <a id="case-g06"></a> |
| G07 | Two items each 48 with gap 4. Set usable width to 99, 100 and 101. | Expect 2, 1 and 1 runs. Hold child metrics fixed before repeating with text scaling. <a id="case-g07"></a> |
| G08 | `Align` with factor 0.5 around a child of width 80 under loose max 240. Compare with `FractionallySizedBox`. | First parent width 40 with possible overflow. Second child receives tight width 120. Verify both returned widths and offsets. <a id="case-g08"></a> |
| G09 | Source `200 × 100`, target `100 × 100`. Compare centered contain and cover. | Contain uses `100 × 50` with 25 above. Cover maps a central `100 × 100` source region starting at 50. Verify actual overflow and clip separately. <a id="case-g09"></a> |
| G10 | Tight `120 × 120` with requested aspect ratio 2. Repeat under loose bounds of that size. | The tight box stays `120 × 120`. Under loose bounds expect `120 × 60`. Include unbounded inputs on both axes as a diagnostic case. <a id="case-g10"></a> |

## Compare the DUI path

Start with [registered inputs](../../rules/input/native-inputs/flutter.v1.json) and [surrounding facts](../../rules/input/native-surroundings.v1.json). In G02 check [inset calculation](../../crates/dui-native-map/src/placement/viewport/insets.rs) for side selection and minimum. In G03 check [`limitWhenOpen`](../../crates/dui-native-map/src/flutter/placement.rs) with the boundedness fact present, false and missing. Missing evidence must stay distinguishable from a known open axis.

For G04–G06 inspect `gap`, `grow`, `flexBasis`, minima, `position` and resolved physical edges. Compare [shared layout](../../crates/dui-layout/src/engine/layout_pass.rs) with independent Flutter sizes and offsets before comparing GPUI. A fact supplied by a host to resolve an input cannot also be the independent proof of that calculation. If only final frames are available, report a geometry comparison and leave source reconstruction open.
