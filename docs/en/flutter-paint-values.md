English | [简体中文](../zh-CN/flutter-paint-values.md) | [한국어](../ko/flutter-paint-values.md)

# Flutter value forms with missing proof

[Findings](flutter-paint-evidence.md) · [Lines and baselines](flutter-paint-text.md) · [Editing and selection](flutter-paint-controls.md) · [Screen cases](flutter-paint-cases.md) · [Table guide](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Of 200 properties, 157 have only positive concrete examples. These examples say nothing about untested inputs. The other 43 have 774 concrete examples. Match their 87 possible direct write alternatives by reader, selected branch and literal. The 147 outputs in [`outputs`](../evidence/flutter/3.50.4/paint/outputs.tsv) give 90 different property and value keys.

| Screened by shape | Supported | No official proof | Placeholder | Total |
| --- | --- | --- | --- | --- |
| Direct candidate | 59 | 31 | 0 | 90 |
| No direct match | 551 | 123 | 10 | 684 |
| Total | 610 | 154 | 10 | 774 |

Of those 59, only 14 selected Flutter. 33 used the common comparison and 12 another host. A `length:dp` match still leaves magnitude, sign, field tests, unit conversion, part, conditions and precedence to check. The 133 negative examples without a match include `elevation` in `rem` and `sp`. The [Flutter declaration](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L12159) writes `dp`. There is no direct reason here to change Flutter elevation handling for those two units.

## 31 concrete values to isolate

`onlyNeg` marks the 5 properties with no positive concrete example. `mixed` means both results occur. The other 28 mixed properties have no negative direct match. Each row below links to [`cells`](../evidence/flutter/3.50.4/paint/cells.tsv) by `pv` and to [write alternatives](flutter-registry-writes.md) by `ra`.

| Property | Group | ID | Value | Rule | Reason |
| --- | --- | --- | --- | --- | --- |
| `blendMode` | mixed | `pv2589–2601` | `plus`, `modulate`, `clear`, `source`, `destination`, `source-in`, `source-out`, `source-atop`, `destination-over`, `destination-in`, `destination-out`, `destination-atop`, `xor` | `ra031` | `upstream` |
| `elevationLight` | mixed | `pv2760` | `overhead` | `ra110` | `upstream` |
| `leadingDistribution` | mixed | `pv2780` | `proportional` | `ra272`, `ra383`, `ra390`, `ra606`, `ra616` | `upstream` |
| `lineStrutFontWeight` | onlyNeg | `pv2827` | `number` | `ra582–583` | `noWinner` |
| `lineStrutFontStyle` | onlyNeg | `pv2833` | `normal` | `ra584–585` | `noWinner` |
| `lineStrutFontStyle` | onlyNeg | `pv2834` | `italic` | `ra585` | `notUsed` |
| `lineStrutLineHeight` | mixed | `pv2840` | `normal` | `ra586` | `upstream` |
| `lineStrutLeading` | mixed | `pv2845` | `font` | `ra588` | `upstream` |
| `lineStrutLeadingDistribution` | mixed | `pv2851` | `proportional` | `ra590` | `upstream` |
| `anchorPlacement` | mixed | `pv2982` | `auto` | `ra041`, `ra502` | `notUsed` |
| `scrollbarPlacement` | mixed | `pv2995` | `right` | `ra161`, `ra519`, `ra543` | `noWinner` |
| `scrollbarPlacement` | mixed | `pv2998–2999` | `top`, `bottom` | `ra161`, `ra519`, `ra543` | `notUsed` |
| `caretCornerRadius` | onlyNeg | `pv3262` | `length:dp` | `ra181` | `noWinner` |
| `selectionHighlightHeight` | mixed | `pv3284` | `auto` | `ra187` | `noWinner` |
| `caretLayer` | mixed | `pv3530` | `above-text` | `ra286`, `ra396` | `noWinner` |
| `selectionHandles` | onlyNeg | `pv3622–3623` | `drops`, `pins` | `ra398–401` | `notUsed` |
| `selectionHandleColor` | onlyNeg | `pv3627` | `color` | `ra190` | `notUsed` |

`upstream` retains an earlier failed assertion (18). `noWinner` has host notes with no eligible comparison (6). `notUsed` has no host note at all (7). See [line metrics](flutter-paint-text.md) and [editing](flutter-paint-controls.md) for 13 values, including all 7 in `onlyNeg`.

## Popup placement, scrollbars and elevation

| Control | Flutter | dui |
| --- | --- | --- |
| [`OptionsViewOpenDirection`](https://api.flutter.dev/flutter/widgets/OptionsViewOpenDirection.html) | [`down`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L180) by default. [`mostSpace`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L609) compares usable space in field coordinates after view insets and transforms. Ties open down. The maximum height has a lower bound of `kMinInteractiveDimension`. | `auto` has no explicit branch in [preferred side](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/anchor/preferred_side.rs#L22). Inspect [area and fallback](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/anchor.rs#L347) separately. Flipping after overflow does not demonstrate choosing the larger side when both fit. |
| [`ScrollbarOrientation`](https://api.flutter.dev/flutter/widgets/ScrollbarOrientation.html) | [Omission](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L484) uses the trailing side for vertical scroll and the bottom for horizontal scroll. An incompatible axis trips a debug assertion. | [Sides](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/scrollbar_placement.rs#L24) also defaults to left in RTL for vertical and bottom for horizontal. Make the thumb visible. Use an opposite explicit side before deleting a default. Test the gutter and track separately. |
| [`Material.elevation`](https://api.flutter.dev/flutter/material/Material/elevation.html) | [Defaults to 0.0](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material.dart#L196) with a nonnegative assertion. Compare the same outline and shadow color after the elevation animation settles. | `ra110` supplies `overhead` as a default. [Shadow casting](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/light_shadow.rs#L191) requires positive height and scene unit. Check shadow extent, tint and fill separately. |

## 13 layer operators

Trace [`Paint.blendMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1456) through [`ra031`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L11319) to the [operator](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/blend/operator.rs#L38). The [stored comparison](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-layer-blend/README.md) uses [`saveLayer`](https://api.flutter.dev/flutter/dart-ui/Canvas/saveLayer.html) under 80% parent opacity. Keep the same source and destination order, transparent regions, group bounds and clipping. Applying a mode to one primitive is a separate comparison.

[`blend`](../evidence/flutter/3.50.4/paint/blend.tsv) covers 52 regions of the saved `modes` and `omitted` windows at 390×844 and 1440×920, each at 1× and 2×. In all 52 regions the two engines change the same pixel positions on bulk omission. Between engines the largest channel difference is 2 with modes and 1 without. Neighborhood counts still differ in all 4 `dstATop` regions. The [single deletion ledger](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-layer-blend/attribution.json) has scores but no separate set of 52 deleted windows here. Rechecking bulk omission cannot validate each isolated deletion. The [aggregate decision](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/flutter-layers.test.mts#L148) stays open for all 13 keys.
