English | [简体中文](../zh-CN/flutter-paint-evidence.md) | [한국어](../ko/flutter-paint-evidence.md)

# Flutter evidence for what appears on screen

[Value checks](flutter-paint-values.md) · [Lines and baselines](flutter-paint-text.md) · [Editing and selection](flutter-paint-controls.md) · [Screen cases](flutter-paint-cases.md) · [Table guide](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**Start with the focused field, its insertion point and the next line of text.** An empty field can match while the caret in a word differs. A paragraph can match on first paint and differ after an update with the same inputs. Both happen in the archived comparisons.

| Screen symptom | What the evidence says | Check next |
| --- | --- | --- |
| Caret stays at the start | All 80 comparisons at nonzero insertion offsets differ. This path only records the SDK offset for measurement. Glyphs can also differ. | [`FP01–05`](flutter-paint-cases.md) · [`caret`](../evidence/flutter/3.50.4/paint/caret.tsv) |
| Wrong selection or handles | The model can hold a highlight and a handle style. Visibility still needs selection, trigger, control family and actual endpoint geometry. | [`FP06–09`](flutter-paint-cases.md) · [`selectionHandles`](flutter-paint-controls.md) |
| Text moves on a change | All 84 line baselines agree for a fresh start. Only 72 agree for an update. Keep both states and the return to the original value. | [`FP10–12`](flutter-paint-cases.md) · [`strut`](../evidence/flutter/3.50.4/paint/strut.tsv) |
| Popup, thumb, shadow or layer differs | Check available space, scroll axis, positive elevation or compositing context first. A failed earlier comparison can keep a value unsupported even with Flutter evidence. | [`FP13–17`](flutter-paint-cases.md) · [`pv2589–2601`](flutter-paint-values.md) |

## Which comparisons count

The [model](flutter-model.md) links Flutter inputs to 200 properties. [`properties`](../evidence/flutter/3.50.4/paint/properties.tsv) counts their concrete examples by the proof selected for GPUI. [`cells`](../evidence/flutter/3.50.4/paint/cells.tsv) retains every full value key. The 3,435 concrete examples include 3,271 supported examples and 164 other results. The 200 additional `unresolved` records are placeholders for missing values. These counts measure the shared renderer’s examples. They give no percentage of a Flutter screen.

| Selected source | Examples | Limit |
| --- | --- | --- |
| `browser` | 2,702 | A previously recorded comparison for a common value. No Flutter entry for these exact keys. |
| `flutter · direct` | 28 | The ledger reports a matching picture and an effect on removal in the recorded context. |
| `flutter · equivalent` | 402 | The case reuses a proven picture. Inspect the original reference, resolved value and deletion control. |
| `otherHost` | 139 | 106 have no Flutter record. Of the other 33, Flutter has 3 direct, 29 equivalent and 1 with no visible effect. |
| `unproved` | 154 | 47 earlier assertion failures, 96 without a host entry, 9 without an eligible result and 2 failed picture checks. |
| `placeholder` | 10 | Percentage lengths for backdrop blur, shadow offsets, blur, spread and border widths. |

The 430 Flutter selections cover 24 properties. On `caretColor=color`, `caretWidth=length:dp` and `scrollbarPlacement=left`, another host wins before a direct Flutter record. Conversely, `blendMode=plus` has a direct result (`ph001`) and an earlier failed assertion (`pv2589`). The aggregate stays unsupported. [`host`](../evidence/flutter/3.50.4/paint/host.tsv) keeps all 520 records across 509 keys. 483 keys fall in the 200 properties. The remaining 26 cover `pixelSnapping` and `scrollbarThickness`. Keep them outside the Flutter style input count until a source path is established.

<a id="other-starts"></a>

## Which input could lead to this property?

At [dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3), start with [`properties`](../evidence/flutter/3.50.4/ui/properties.tsv) and [`receivers`](../evidence/flutter/3.50.4/ui/receivers.tsv) or use the [constructor lookup](flutter-widget-roles.md#lookup). Of 7,526 positions, 2,405 have a candidate property through a field or getter and 327 through a nested member. Their overlap is 129, so the union is 2,603. The remaining 4,923 include keys, events, content, semantics and other dependencies. Check their [screen effect](flutter-screen-effects.md) first.

| `link` | Properties | `positive` | `mixed` | `onlyNeg` |
| --- | --- | --- | --- | --- |
| receiver | 73 | 53 | 16 | 4 |
| member | 8 | 3 | 4 | 1 |
| both | 110 | 94 | 16 | 0 |
| separate | 9 | 7 | 2 | 0 |
| Σ | 200 | 157 | 38 | 5 |

For each registry key, `joins` counts matched field and getter pairs. `plain` is a subset of `storage`. Exclude `ignored` spelling pairs. For a bundle use `expanded` to find the number of paths, then [check every member](flutter-bundle-fields.md). `leaves` counts incoming paths and `parents` lists their roots. There are 2,034 receiver keys in the first join. From 120 bundle roots, 8,712 possible paths reach 703 member keys. The two sets share 22 keys. Of 3,740 keys, 1,025 remain outside both searches. Preserve them for other sources.

For each property, `inputs` and `viaMember` count distinct positions per route. Subtract `overlap` to get `either`. `missing` counts positions in that union with no direct argument supply. The [paint columns](flutter-paint-fields.md) describe independent archived examples. A property can have a positive example from a different producer. To check a particular value, require the actual state, unit, layer, writer and visible outcome.

| Other starting point | Property | One independent control |
| --- | --- | --- |
| [`fr2595`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L106) · [`fr2598`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/placeholder_span.dart#L45) | `verticalAlign` | Insert an inline child with known baseline and height. Compare default bottom, middle and baseline with a supplied text baseline. Omit the [required baseline](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L82) as a debug control. Check the actual line and child origins. |
| [`fr0295`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1505) · [`fr0296`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1545) | `strokeLineJoin` · `strokeMiterlimit` | Use one acute corner with a fixed stroke width above 0. Compare miter, bevel and round. On miter vary the limit from default 4 to 0 and inspect the tip. Verify stroke coverage before assigning a join difference. |
| [`fr0302`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2920) | `fillRule` | Use two nested contours in the same direction. Compare the central pixel under default nonzero winding and even-odd filling, then reverse the inner contour. Verify clipping separately. |
| [`fr2666`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L710) | `textFillColor` · `textStrokeColor` · `textStrokeWidth` | Switch a foreground paint between fill and stroke on the same glyph. Vary stroke width from 1 to 3. Capture ink interior, edge and baseline. Check the [color conflict](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L511) separately. This receiver can also contribute `color` through a different form. |
| [`fr3537`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L75) · [`fr3695`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L419) | `initialScrollOffsetX` · `initialScrollOffsetY` | For each axis compare default 0, initial 40 and previously saved 80 within the available extent. Toggle [offset retention](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L100) and replace the controller. For tracking, check the last attached position that actually updated. Record the visible item and first hit on each axis. |

## What to investigate first

For 43 properties with at least one unsupported example, [match the forms emitted by the registered writers](flutter-paint-values.md). Among the 164 unsupported examples, 31 match a direct form on 15 properties. Start with the 7 forms of the 5 properties that have no supported concrete example. Include a form only if the target screen can reach it. Preserve the remaining 133 for indirect, inherited, token, unit or other source checks.

The [original measurements and decision rules](flutter-paint-fields.md) remain versioned separately. This is a static recheck of existing files. No application or renderer ran. The next version, the two viewers, device input and a real application flow remain `unverified`. A future demonstration cannot substitute for this comparison.
