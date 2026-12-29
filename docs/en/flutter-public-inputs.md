English | [简体中文](../zh-CN/flutter-public-inputs.md) | [한국어](../ko/flutter-public-inputs.md)

# Flutter inputs beyond the style inventory

[Next steps](flutter-next.md) · [All 4,149 members](../evidence/flutter/3.50.4/reverse/members.tsv) · [69 other writes](../evidence/flutter/3.50.4/reverse/external-writes.tsv) · [Switch example](#thumb)

**A switch icon can reach a content slot even if its name is missing from the style inventory.** Check what selects it and how large it is when painted. The same distinction matters for gestures, selection and accessible values.

[dui `884803166`](https://github.com/de-novo/dui/tree/88480316640f6c3d04c0851374e4d0c06010cec1) · [Flutter `3.50.4`](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3) · Dart `3.14.4` · analyzer `14.8.0` · [#2033](https://github.com/de-novo/dui/issues/2033)

## Count from declarations

Join [declarations](flutter-record-fields.md) to [operations](flutter-decisions.md) by `id` in the retained SDK. Among 47,664 identities, 201 are outside the selected mobile imports and 611 more lack the recorded export. Take 46,852 with `mobile=1` and `exported=1`. Export visibility alone permits no assumption about protected access, a particular OS or a running app.

| Pass | Count | Recheck |
| --- | --- | --- |
| `field` · `variable` · `setter` · `library-setter` | 19,181 | Keep readback, calls, parameters and type names in their own [tables](flutter-arguments.md). |
| `role=constant` | 11,770 | Inspect each chosen color or symbol at its consumer. |
| [Receiver](../evidence/flutter/3.50.4/registry/receivers.tsv) `target` ∪ `writer` | 3,262 | 3,004 fields and 258 setters. Count a shared declaration once across all 3,740 spellings. |
| [Remainder](../evidence/flutter/3.50.4/reverse/members.tsv) | 4,149 | 3,768 fields, 83 variables, 296 member setters and 2 library setters. No exact style receiver name in this group. |

Intersect the remainder with the [prior selector](../evidence/flutter/3.50.4/registry/style.tsv). All 23 public misses reappear under [`H01–H12`](flutter-missing-effects.md). The other 4,126 were outside that selector. The [905 unconverted entries](flutter-screen-effects.md) start from registered paths. Keep the two counts separate. Among 2,874 explicit getters, 649 are receiver targets. Preserve the other 2,225 as [reads](flutter-access-paths.md).

## Look up a member

1. Open [`members.tsv`](../evidence/flutter/3.50.4/reverse/members.tsv) by path. Match `site` with [unit, source and hash](../evidence/flutter/3.50.4/sources.tsv). Join `via`, `operation` and `limit` to the operation by ID. There are 3,950 direct leads and 23 base leads. For the other 176 follow [additional evidence](flutter-use-gaps.md). A missing body link cannot rule out a caller.

2. Join `inputs` to [argument keys](flutter-arguments.md) on exported mobile callables. Match constructor `fields` by ID and setter arguments by their owner ID. This gives 7,323 pairs from 6,882 positions. The 316 members without these links need a declaration initializer, indirect use or another producer. Check `omission`, `defaults` and `probes` per argument. Their sets summarize alternatives. Preserve nullability, assertion routes and resolved types on the original row. `widgetInputs` counts matching [widget positions](flutter-widget-roles.md).

3. `accesses` and `writes` count read plus write and write alone on [receiver paths](flutter-access-paths.md). `exposures` counts export rows for the member itself. `accessFR` checks receiver spellings including inherited paths. `readCandidate` follows the local or inherited getter after a setter. Verify that the getter returns the value written. Match `proofs` to [case labels](../evidence/flutter/3.50.4/effects/labels.tsv) by exact name. Only 218 members have one or more of the 224 member and case pairs in the 6 [content and surroundings files](flutter-fixtures.md). A fixture can exercise an input indirectly.

## Start with one change

After `H01–H12` take the first [operation role](flutter-decisions.md) for each remaining ID. Use these examples to choose a comparison. Verify that the same mechanism applies before reusing a test. Each row is a group of declarations, with a single example.

| ID | Role | Count | Example | First comparison |
| --- | --- | --- | --- | --- |
| FW01 | `presentation` | 23 | `widgets.CustomPaint.foregroundPainter` | Replace just the foreground. Check paint order against a fixed child. |
| FW02 | `resolvedStyle` | 39 | `material.Switch.thumbIcon` | Compare each resolved glyph at both ends and halfway. |
| FW03 | `geometry` | 143 | `widgets.DisplayFeatureSubScreen.anchorPoint` | Move the anchor across a hinge. Compare the chosen sub-screen and clip. |
| FW04 | `timing` | 209 | `animation.AnimationController.duration` | Hold the elapsed time fixed, then the normalized progress. |
| FW05 | `setter` | 160 | `animation.AnimationController.value` | Write past a configured endpoint. Check readback, listener and frame. |
| FW06 | `contract` | 97 | `widgets.TextEditingController.selection` | Reverse the endpoints. Check selection, composing range and caret side. |
| FW07 | `stateInput` | 138 | `material.SwitchListTile.selected` | Hold the value fixed. Change row emphasis alone. |
| FW08 | `boolean` | 306 | `material.Switch.value` | Reject and then accept the same change request. |
| FW09 | `interaction` | 686 | `material.TextField.controller` | Replace the controller with equal text but different selection. |
| FW10 | `semanticsInput` | 227 | `material.ProgressIndicator.semanticsValue` | Hold the fill fixed. Compare the computed and supplied announcement. |
| FW11 | `callback` | 696 | `material.Switch.onChanged` | Remove the callback. Check disabled appearance and available action. |
| FW12 | `builder` | 110 | `widgets.Image.errorBuilder` | Fail a local image load and recover with a different key. |
| FW13 | `composition` | 415 | `material.Scaffold.body` | Swap the body. Check child identity below an unchanged bar. |
| FW14 | `resource` | 37 | `widgets.Icon.icon` | Compare a bundled glyph with a missing face and the empty slot. |
| FW15 | `environment` | 48 | `widgets.MediaQueryData.devicePixelRatio` | Keep logical bounds fixed. Check resource choice and physical edges. |
| FW16 | `data` | 527 | `material.ProgressIndicator.value` | Compare an absent value and zero at the same time. |
| FW17 | `openType` | 41 | `widgets.FormField.initialValue` | Edit, change the supplied initial value, then reset. |
| FW18 | `infrastructure` | 224 | `material.ExpansionTile.controller` | Track an explicit expand request. Defer unrelated diagnostics. |

## Follow the write

Of 1,846 reader writes, 1,362 land on 516 members here. Of these 516, 296 are setters, 219 are mutable fields and 1 is the [protected `late final` painter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1438-L1442). Its [initialization](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1483) is not a repeatable public setting. The 2 library setters have no class receiver. For `TextEditingController.value` match the write on `sdk39520` with the inherited `ValueNotifier.value` read on `x0302`. For `ServicesBinding.systemContextMenuClient` and `WidgetInspectorService.isSelectMode` no matching getter appears under this check. Follow the consuming command instead.

For the [69 remaining writes](../evidence/flutter/3.50.4/reverse/external-writes.tsv) outside the reader, compare `targetFR` by declaration and `receiverFR` by public spelling. Of 41 on private owners, 26 lead to registered clip or physical model inputs. For the others track [tap start and reset](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L497-L501) on 8 paths, [platform view hit tests](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L851-L861) on 2 and [restored values](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L139-L156) on 5. The other 28 writes comprise 15 typed list paths, 9 notifier or listener paths and 4 matrix rows. Compare the dependent value, notification or transformed bounds only when the screen consumes them.

<a id="thumb"></a>

## FW02 · One switch, two icon sizes

Start with [`CC068`](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/fixtures/native-content/flutter.json#L339-L343). The [composition rule](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/input/content.v1.json#L142-L143) sends `thumbIcon` to the nested switch. The [slot rule](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/input/content.v1.json#L248) selects `icon`. The [generic icon](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/input/content.v1.json#L22) and recorded slot give `fontSize=24`. The pinned [painter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1819-L1839) uses size `16` for an icon without a size. These values describe different stages. Check the final glyph and thumb independently. The fixture also omits the [required nullable callback](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch_list_tile.dart#L175-L193). Record it explicitly on a real widget.

| Step | Vary | Check |
| --- | --- | --- |
| FW02-A | [`SwitchListTile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch_list_tile.dart#L579-L675) · `selected=false` · `value=true` | Tap the label and control separately. Reject then accept the request. [Row emphasis](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch_list_tile.dart#L51-L57), the callback and committed value can differ. Test `onChanged=null` separately. |
| FW02-B | [`Switch.thumbIcon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1004-L1012) · [`SwitchThemeData.thumbIcon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1004-L1012) | Resolve each [state set](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart#L298-L307) with and without `selected`. A null result tries the theme for that end. An icon object with null glyph data blocks this fallback. |
| FW02-C | [Material 3](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L2315-L2370) · [`thumbRadiusWithIcon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L2370) | At rest with no image compare the off radius `8` with `12` for an icon. [Icon presence](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1065-L1071) affects radius even if the painter skips the glyph. On radius is `12`. Repeat with only an inactive image. |
| FW02-D | [`position.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1512) · `0.49 → 0.50 → 0.51` | Use distinct glyphs and colors. The [glyph](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1670-L1676) switches to active at equality. Color interpolates. Compare explicit size `24` and omission. Record the position separately from elapsed time. |
| FW02-E | [`Switch.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L925-L950) · [`CupertinoSwitch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L729-L736) | Test theme-only icons with no custom adaptation. The [default adaptation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1892-L1908) keeps the Android theme and returns empty switch settings on iOS. The [Cupertino painter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L1334-L1342) also uses `16` by default. Check explicit color and a disabled control separately. |

The [host input](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/scripts/platforms/flutter-host/test/dressed.dart#L223-L240) fixes a red plus on a checked switch. Its [saved entry](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/controls/measured/flutter-styles.v1.json#L57) cannot establish the entire transition. At the same device scale and font capture a native reference, resolved value, model slot, glyph bounds and pixels at each position in both viewers. Repeat with a dark theme and changed text scale independently. Keep these comparisons `unverified`. No app, viewer or widget test ran in this review.
