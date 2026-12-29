English | [简体中文](../zh-CN/flutter-state.md) | [한국어](../ko/flutter-state.md)

# Flutter state, theme and text resolution

Use the [declaration snapshot](flutter-declarations.md) and the [package differences](flutter-packages.md). Separate the controller's input, the proposed event, the value accepted on rebuild, the resolved style of a part and its semantics. A screenshot cannot establish which callback fired. The cases below are source-based predictions.

## State resolution

[`WidgetState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L168) declares `hovered`, `focused`, `pressed`, `dragged`, `selected`, `scrolledUnder`, `disabled` and `error`. The 8 flags have 256 subsets. Use all subsets only to examine a supplied pure resolver with fixed inputs. For event replay require a real state source. Disabled interaction should suppress hover, focus, pressing and dragging. Keep observed transitional or externally supplied combinations with their provenance. Never infer that a widget produces all subsets.

Of 205 direct `WidgetStateProperty` parameters, distinguish an omitted property, a null property, a resolver returning null and a concrete value such as transparent color. [`WidgetStateMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L1008) uses the first matching entry in map iteration order. An unmatched nullable result becomes null. An unmatched non-nullable result raises `ArgumentError`. A callback can use a different order. Preserve its returned result or keep the value unresolved.

| Case | Comparison | Decision |
|---|---|---|
| S01 | `{pressed, selected}` | Reverse two matching constraints. Also place `WidgetState.any` first and last. Preserve the winning entry. <a id="case-s01"></a> |
| S02 | `{disabled, selected}` | Start selected, then remove all enabling inputs. Check committed selection, actionable semantics, disabled style and suppressed callbacks. <a id="case-s02"></a> |
| S03 | `{focused, error}` | Inject a validation failure without losing focus. Compare border, supporting text, label and semantic description before blur. <a id="case-s03"></a> |
| S04 | `{hovered, pressed}` → `{}` | Pointer down, move outside and cancel. A press effect may appear without an accepted action. Test touch without hover separately. <a id="case-s04"></a> |
| S05 | `dragged`, `scrolledUnder` | Drive a thumb and scroll content beneath a bar separately. Observe each owning part before assuming either state exists on its parent. <a id="case-s05"></a> |

## Enabledness and selection

The [shared binding](../../rules/controls/bindings.v1.json) has rules for null `onPressed` and `onChanged`. Verify the effective result for each owner. A missing argument, an explicit null, a disabled wrapper and an unresolved callback are distinct. These comparisons identify risks to check in a full pipeline.

| Source | Rule and check |
| --- | --- |
| C01 · [ButtonStyleButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L242), [CupertinoButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L296) | `onPressed` or `onLongPress` enables the button. Test all 4 pairs, especially long press alone. |
| C02 · [IconButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icon_button.dart#L814) | Long press is gated by `onPressed`. Check semantics and focus even when the icon stays visible. |
| C07 · [Checkbox](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox.dart#L615), [ToggleableStateMixin](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart#L242) | Tri-state proposals cycle `false → true → null → false`. The style set marks true and null selected. At null the checkbox emits checked false and mixed true. Rejection must preserve the prior value. |
| C08 · [Switch](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1075) | Read the semantic toggle separately from the thumb animation. Disable mid-drag and capture cancellation, callback count and next parent value. |
| C09 · [Radio](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/radio.dart#L475) | Explicit enabledness takes priority. Otherwise a callback, a group registry or an inherited typed group can enable the item. Check group selection, local enabledness and the debug precondition for explicit true. |
| C13 · [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1182) | Resolve `enabled` on the widget, then decoration, then true. Compare read-only and disabled under selection, copy, edit and focus. |
| C72 · [RawChip](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/chip.dart#L1016) | A body tap needs `isEnabled`, `tapEnabled` and either press or selection. Press and selection callbacks conflict. Check deletion separately. |

## Resolve a style for each part

1. [Select the Material app theme](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L995). System mode follows platform brightness. In dark mode with high contrast, try `highContrastDarkTheme → darkTheme → highContrastTheme → theme → ThemeData()`. Skip inapplicable branches in other modes. Remove each theme independently. A supplied dark theme can win over the ordinary high-contrast theme.
2. [Resolve button properties](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L382) against the same state set. For ordinary properties use the first non-null result from widget, component theme and default style. A resolver returning null allows the next source. A transparent color is a supplied result. Do not apply this order indiscriminately to other controls.
3. For a button icon, compare widget icon, theme icon, widget foreground, theme foreground, default icon and default foreground in that order. Test a theme icon color against a conflicting widget foreground. Compare the label and icon independently.
4. For [Cupertino dynamic colors](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L1012) cross brightness, high contrast and base or elevated interface level. Assign distinct values to all 8 combinations. Repeat with equal variants. The dependency may disappear when values are identical. Capture resolved components, color space and opacity before compositing.
5. For [tap target size](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L578) measure visual density, visual shape, padding, outer hit rectangle and semantics bounds. Padded targets use the Material minimum adjusted by density. Shrink wrapping removes that additional minimum. Constraints still apply. Hit the center, outer padding and just outside.

## Text scale and direction

[`Text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L724) merges the inherited style when the local style is missing or inherits. Check bold text and spacing overrides after merging. Prefer `textScaler`. Older calls can supply a linear `textScaleFactor` instead. Supplying both fails a debug check. Omission of both uses `MediaQuery`. A [system scaler](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2527) delegates to the platform. See [nonlinear scaling](https://docs.flutter.dev/release/breaking-changes/deprecate-textscalefactor).

| Case | Controlled change | Compare |
|---|---|---|
| S06 | `12 / 16 / 32` × `1.0 / 1.3 / 2.0` | Supply linear scalers as controls. Record the scaled size per original font size, line breaks, baseline, truncation and card height. <a id="case-s06"></a> |
| S07 | `SystemTextScaler` | Keep actual platform samples for the same 3 sizes. A single multiplier cannot establish a nonlinear curve. Missing platform samples remain unconfirmed. <a id="case-s07"></a> |
| S08 | `ko / ar / en` | Keep width fixed. Toggle direction, bold, line height, letter spacing and word spacing independently. Record bidi runs, caret and fallback font identity. <a id="case-s08"></a> |
| S09 | `light → dark → light` | Change theme while focused and composing. Compare the initial, intermediate and settled styles. Preserve selection, composition and scroll position unless the app resets them. <a id="case-s09"></a> |
| S10 | `LTR → RTL` | Compare directional and absolute padding, icon mirroring, traversal and hit positions. Toggle locale independently. A direction change alone need not translate text. <a id="case-s10"></a> |

Apply these checks to the [transition cases](flutter-transitions.md). Record each input source, effective value, winning layer, affected part and reason for any missing observation. Keep a separate record for device speech, native keyboard and platform text scaling.
