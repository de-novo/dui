English | [简体中文](../zh-CN/flutter-omitted-inputs.md) | [한국어](../ko/flutter-omitted-inputs.md)

# Flutter · what happens when an argument is omitted?

[Defaults](flutter-input-defaults.md) · [Positions](../evidence/flutter/3.50.4/omission/positions.tsv) · [Constructors](../evidence/flutter/3.50.4/omission/indirect.tsv) · [Contracts](../evidence/flutter/3.50.4/omission/contracts.tsv) · [Receiver choices](../evidence/flutter/3.50.4/omission/receivers.tsv)

**First find the caller.** A range slider supplies an overlap flag even when a shape allows omission. A theme can derive brightness even when the field search ends early. The declaration, receiver, supplied argument and painted result can all differ.

[dui `8ed81ec41`](https://github.com/de-novo/dui/tree/8ed81ec4100c7222927f09f31bbf22b5e09f2e24) · Flutter `3.50.4` · Dart `3.14.4` · analyzer `14.8.0` · [#2033](https://github.com/de-novo/dui/issues/2033)

## Reconcile the positions

Take the callable ID before the dot on each [input key](flutter-input-paths.md). Of 24,194 positions, 23,634 have both export and mobile flags on the callable. Keep 458 reached only by imports and 102 outside separately. The exported set includes 1,119 required arguments that admit null. Explicit null and absence have different rules.

| Link | Count | Interpretation |
| --- | --- | --- |
| `member` | 11,029 | A constructor reaches at least one [exported member](flutter-public-inputs.md) in `fields`. Keep all targets. |
| `otherTarget` | 1,436 | 809 other targets. 50 positions reach a registered target or writer even though this field search misses the public set. |
| `body` | 295 | No recorded field. 238 other uses, 27 name leads, 28 checks and 2 without a reference. |
| `method` · `function` · `setter` | 9,856 · 462 · 556 | Separate calls from construction. The last group includes 2 library setters. |

Open [1,731 indirect positions](../evidence/flutter/3.50.4/omission/indirect.tsv) by `input`. Follow `fields` and `reach` in the argument table. `spelling` retains 624 registration leads by name. Join `grade`, `goal` and `usePath` to the [transfer search](flutter-handoffs.md). Verify the selected field before assigning any property.

**FO14 · theme.** At [`sdk27075.15`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L423-L448) compare a supplied brightness, omission with a dark scheme and omission of both. The effective choice follows the explicit argument, the scheme and finally `Brightness.light`. Conflicting supplied values hit a debug assertion. Keep the seed and primary swatch out of this comparison. Check the surface and its foreground separately.

## Where the interface supplies no expression

All 127 `no-body` positions remain in [contracts](../evidence/flutter/3.50.4/omission/contracts.tsv). 104 are exported mobile inputs, 16 are windowing declarations reached by import only, and 7 are outside the mobile roots. No desktop or Web behavior is inferred. Join [alternatives](flutter-implementation-fields.md) by `input` and `route` to [receivers](../evidence/flutter/3.50.4/omission/receivers.tsv). Match named arguments by name, positional ones by ordinal. There are 63 route and argument pairs where the named position moved.

The 120 in scope give 1,147 pairs on 355 routes. Of these pairs, 25 select an explicit `false` and 1,121 reach an implicit `null`. The remaining `sdk28186.3` → `ir028862` still leads to abstract `InputBorder.paint`. Keep it unresolved. Check `first` for the local use. A null may be replaced, copied, ignored or asserted. The 11 contracts with `noRead` in the [earlier search](flutter-implementation-unread.md) need an independent consumer before attributing a visible effect.

| ID | Group | Inputs | Pairs | Comparison |
| --- | --- | --- | --- | --- |
| FO01 | Drawing | 7 | 8 | Compare scaling, paths, placeholder baselines and image dimensions below. |
| FO02 | `SceneBuilder` | 12 | 12 | Compare a fresh layer with reuse. Hold the filter fixed when changing the backdrop group. |
| FO03 | `SemanticsUpdateBuilder` | 2 | 2 | [Missing label or hint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L2225-L2228) reaches the native call as an empty string. Check the actual action and announcement. |
| FO04 | Diagnostics | 3 | 33 | Keep inspector formatting outside app content unless a visible overlay depends on it. |
| FO05 | `PointerEvent` · `handleTapCancel` | 24 | 693 | Vary local position or cancellation alone. For each event class compare preserved fields and the eventual recipient. |
| FO06 | `CupertinoLocalizations` | 1 | 1 | [Default day text](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/localizations.dart#L433-L440) for day `7` alone and with Monday. Keep language and selected date fixed. |
| FO07 | Slider | 22 | 63 | Compare track, marks, thumb and value indicator separately. |
| FO08 | `InputBorder` · `InteractiveInkFeatureFactory` | 8 | 46 | Hold the field fixed. Move the label gap or change one ink clip at a time. |
| FO09 | Painting | 10 | 103 | Compare directional borders and gradients in both directions. Check image repaint and embedded span size separately. |
| FO10 | Layout | 7 | 19 | [Flow](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flow.dart#L350-L370) supplies an identity transform on omission. Also isolate reveal rect, axis and partial scroll extent inputs. |
| FO11 | `MethodCodec` | 2 | 4 | Only when a failure reaches the screen, vary message and details independently. |
| FO12 | Widgets | 6 | 104 | Change one inherited aspect. Isolate action context, route result and handle tap in separate runs. |
| FO13 | Windowing | 16 | 59 | Retain import evidence only. Require an exposed mobile route before a screen check. |

## FO07 · label and thumb overlap

1. Select [`sdk24653.6`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L206-L221) and inspect `isOnTop`. It is the only no-body input with both omission outcomes in this lookup. [Paddle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_value_indicator_shape.dart#L605-L639) supplies `false`. [Rectangular](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_value_indicator_shape.dart#L335-L368), [rounded and drop](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L1275-L1383) accept null but later force a value when choosing the stroke. For a direct shape test supply every other dependency, especially text scale and overflow size. Omit only this argument. A forced null is an expected error if that expression runs. For `sizeWithOverflow` follow position `9` to `14` on Paddle.

2. In the slider use enabled controls with both labels visible. [The lower layer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L1704-L1763) gets `false`. For the [upper label](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L1765-L1851), compare center separation against the sum of the label half widths plus start offset minus end offset in LTR. Reverse the offset difference in RTL. The upper thumb compares against the preferred thumb width. Both comparisons use strict less than. Test the last selected thumb in both orders.

3. With half widths `18` and `22`, zero offsets and thumb width `20`, try separations `19, 20, 39, 40`. Predicted label and thumb flags are `11, 10, 10, 00`. Use contrasting overlap strokes. Repeat after text scaling with newly measured widths. A matching slot alone cannot establish which branch painted.

## FO01 · an absent dimension

- [`Canvas.scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L7795) uses `sx` for absent `sy`. Compare `sx=2` with `sy` omitted and `sy=1`. On a [placeholder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L3764-L3783), compare a missing baseline offset with zero. The fallback is height before scaling. Check required baseline information for baseline alignment in debug.

- With a `3 × 2` source the [image descriptor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L9113-L9132) treats nonpositive target dimensions as absent. Neither supplied gives `3 × 2`. Height `3` alone gives width `5` by [rounding](https://api.dart.dev/dart-core/num/round.html). Width `4` alone gives height `2` by [truncation](https://api.dart.dev/dart-core/num/operator_truncate_divide.html). Width `1` alone can therefore pass height `0` onward. Keep the native decode outcome open.

All predictions are `unverified`. Preserve dispatch, input, effective value, model conversion, layout, each viewer and independent comparison separately. No application or test ran.
