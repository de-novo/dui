English | [简体中文](../zh-CN/flutter-paint-controls.md) | [한국어](../ko/flutter-paint-controls.md)

# Flutter editing, focus and selection

[Findings](flutter-paint-evidence.md) · [Value checks](flutter-paint-values.md) · [Lines and baselines](flutter-paint-text.md) · [Screen cases](flutter-paint-cases.md) · [Table guide](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**Record the literal text, the field, the two selection endpoints and the focus owner in the same frame.** A width match in an empty field says little about placement after input. Check [the editing cases](flutter-paint-cases.md) before relying on a saved style comparison.

## Position and direction

A [Flutter offset](https://api.flutter.dev/flutter/dart-ui/TextPosition/offset.html) indexes a [Dart string](https://api.dart.dev/dart-core/String-class.html) in UTF-16 code units. [`TextPoint`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-core/src/source_model/text_selection.rs#L24) uses UTF-8 bytes in a particular text node, at a character boundary. For unchanged text `A한😀é` the last two scalars are `U+0065 U+0301`. The table uses that exact sequence.

| After | UTF-16 | UTF-8 |
| --- | --- | --- |
| Start | 0 | 0 |
| `U+0041` | 1 | 1 |
| `U+D55C` | 2 | 4 |
| `U+1F600` | 4 | 8 |
| `U+0065` | 5 | 9 |
| `U+0301` | 6 | 11 |

UTF-16 offset 3 splits the surrogate pair. Offset 5 lies on a scalar boundary inside a combined grapheme. Reject an invalid conversion and verify grapheme movement with the SDK. Preserve [base, extent](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing.dart#L13), affinity and composing range before ordering the endpoints. An invalid negative offset, reversed selection, wrapped line, obscured text or replacement span requires its own source correspondence. Never guess a point from glyph width.

## Three independent decisions

| Check | SDK | dui |
| --- | --- | --- |
| Focus and position | The [caret painter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L3050) requires a valid collapsed selection. Keep [the local rect](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1810), scroll offset, cursor visibility, blink phase and focus separately. | [Focus flag](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/caret.rs#L42) on `textarea` or `input` of kind `text`, `search` or `number`. [The control path](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/control_text.rs#L428) starts on the first line, at its far edge for RTL. No general insertion offset appears here. |
| Shape | [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L904) defaults to 2.0 dp width with nullable radius and height. [Paint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L3033) takes a radius with both axes. | [`ra181`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L13050) takes `x` in dp with [`x=y`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/resolution/bindings.rs#L148). [GPUI](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/caret.rs#L172) limits the radius to half the width. Keep elliptical radii unresolved on this path. |
| Order | [`paintCursorAboveText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L909) defaults to `false`. [Material on iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1592) and [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1613) supply `true`. Check the platform offset and effective radius too. | [Layer choice](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/caret.rs#L60) depends on shape when no layer remains. Compare deleting the author's setting and removing widget context separately. |

## What the saved comparisons establish

[`EditableText` controls](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/scripts/platforms/flutter-host/test/caret_controls_test.dart#L35) use a 240 dp field. [`caret`](../evidence/flutter/3.50.4/paint/caret.tsv) joins 232 original comparisons and 32 removals at two sizes and two densities. [The conversion fixture](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/flutter-caret/editable.mts#L1) records the selection for measurement only. The numbers are full-window differences.

| Case | Suffix | Windows | Same field | Exact pixels | Fewer differences |
| --- | --- | --- | --- | --- | --- |
| Empty | `default`, `other`, `wide` | 48 | 36 | 36 | 0 |
| CJK | `insert0`, `insert1`, `insert2`, `insert3` | 64 | 48 | 0 | 0 |
| Latin | `latin0`, `latin2`, `latin5` | 48 | 36 | 0 | 0 |
| Layer | `implicit`, `under`, `over` | 48 | 36 | 0 | 0 |
| Square | `square` | 8 | 8 | 8 | 2 |
| Round | `smaller`, `round` | 16 | 16 | 0 | 4 |
| Remove | `wide-delete`, `over-delete` | 32 | 24 | 0 | 0 |

At 15 dp all 60 model fields start 3 dp too low. At 23 dp, 390×844 and 1×, the SDK x positions for `水水水` at offsets 0–3 are 0, 23, 46 and 69 dp. The corresponding pixel differences are 116, 233, 233 and 235. All 80 windows with offsets above 0 differ. Position, field origin and glyph coverage can all contribute.

In the [corner scores](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret-proof/corners.json) all 16 curved controls differ. A 7×13 dp bar in a 30 dp line starts at 9 dp at 1× and 8.5 dp at 2×. For a 3 dp radius the scores are 20 and 36 differing pixels. [`order`](../evidence/flutter/3.50.4/paint/order.tsv) keeps a separate [32 layer comparisons](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret-proof/layers.json). Removing the setting while preserving the default always has the same difference count as implicit. Removing context increases the count in all 32. Equal counts alone cannot establish pixel identity. These two tables were checked against records. The full corresponding raw windows are missing here.

## Selection and handles

| Step | Boundary |
| --- | --- |
| [`showSelectionHandles`](https://api.flutter.dev/flutter/widgets/EditableText/showSelectionHandles.html) | [Default false](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L886). [Overlay update](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4572) also needs controls or a context menu builder on this path. [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1381) checks gesture flags, keyboard cause, read-only collapse, enabled state and text. Long press and handwriting can pass before the nonempty check. [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1198) suppresses collapse and keyboard changes. |
| [`ra398–401`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L15115) | When true, each of two Material selectors writes `drops` and each of two Cupertino selectors writes `pins`. The four desktop cases and null skip this write. Missing selects null. False has no effect. Preserve unsupported custom controls. |
| [`textSelection`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L99) | [Nonempty ranges](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L263) feed drawn fragments. [Highlight geometry](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L141) determines the first left and last right endpoints. `ra187` maps `max` to [`auto`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L541). Check bidi order, multiple lines and clipped fragments. This route cannot establish a single collapsed handle. |
| [`selectionHandles`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/selection_handles.rs#L37) | [Painting](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/paint_tree.rs#L165) needs both endpoints. Each needs its owner box and parent text style. The drops are 22 wide. Pins use a 12 disc, a 2 stem and 10.5 outside the line. Verify the actual touch region independently. |
| [`selectionHandleColor`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/selection_handles.rs#L108) | `ra190` writes RGBA. [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_selection.dart#L83) falls back to the primary scheme color. [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_selection.dart#L125) reads its theme and can reserve an invisible collapsed box. The shared painter falls back to text color then black. Supply a theme with a primary color distinct from both. |
