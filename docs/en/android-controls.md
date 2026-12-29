English | [简体中文](../zh-CN/android-controls.md) | [한국어](../ko/android-controls.md)

# Android control bindings

[Screens](android-ui.md) · [Property routes](android-inputs.md) · [Kinds across families](../evidence/android/model/kinds.tsv) · [Host limits](android-host.md) · [Material and AndroidX](android-libraries.md)

At [`1c52849964d004075f88f1a973eb6bba32444f2a`](https://github.com/de-novo/dui/commit/1c52849964d004075f88f1a973eb6bba32444f2a) the same visible kind can have several bindings. Retain the actual source family, original name, instance and theme. Compare the active state after the action and after re-entry. All trials below remain unverified.

## Resolve an instance

| Family | Bindings | Kinds | Class arguments | Shared rules | Selected recipe by kind |
| --- | --- | --- | --- | --- | --- |
| `android` | 90 | 52 | 40 | 17 | `android-views` 52 · `android-material` 36 · `material3` 2 |
| `android-material2` | 30 | 27 | 24 | ↑ `android` | `android-material2` 30 |
| `compose` | 176 | 61 | 193 | 14 | `compose` 139 · `material3` 37 |

Across the 296 rows there are 76 distinct declared kinds. Views contributes 52, Compose 61, and 37 overlap. The last column counts registrations whose starting kind resolves in that look or an inherited one. It cannot establish a matching recipe for every size, variant, slot, style override or state. Inspect the [name order](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/crates/dui-native-map/src/content/names.rs#L63-L109) and [binding resolution](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/crates/dui-native-map/src/content/bindings.rs#L92-L137).

| Record | Tables | What to retain |
| --- | --- | --- |
| `controls.tsv` | [Views](../evidence/android/model/views/controls.tsv) · [Compose](../evidence/android/model/compose/controls.tsv) | Record the binding family, kind, declared `look`, first `recipe`, variants, overrides and rules for absent arguments. Preserve `size` and initial `state` separately. A dash denotes absence. |
| `arguments.tsv` | [Views](../evidence/android/model/views/arguments.tsv) · [Compose](../evidence/android/model/compose/arguments.tsv) | `*` marks shared rules. Keep explicit null, absent, defaulted, bound and callback-derived input distinct. Inspect slots, numbers, ranges and conditional kind changes. |
| `dui.tsv` | [Views](../evidence/android/model/views/dui.tsv) · [Compose](../evidence/android/model/compose/dui.tsv) | Follow the pinned files for remaining context. A recipe can rely on another look. A short name can have more than one plausible platform owner. Use the official project toolchain to settle types. |

The [Material comparison](../evidence/android/model/views/material.tsv) expands `com.google.android.material.` for each of 30 Material 2 keys. There are 29 same-kind base matches. `switchmaterial.SwitchMaterial` lacks this spelling match. Compare it with `materialswitch.MaterialSwitch` only after resolving the actual widget and selected theme. Preserve the distinct fallbacks for `MaterialCardView` and `MaterialDivider`.

## First checks by visible consequence

| Decision | Views / XML | Compose | Unresolved until observed |
| --- | --- | --- | --- |
| State | `checked` → `checked`, `enabled=false` → `disabled`. Inspect the selected-state override on `MaterialButton`. | `Off`, `On`, `Indeterminate` resolve differently in `state`. `RadioButton.selected` uses `checked`. | Compare initial, pressed, canceled, accepted, disabled and restored states. Count actual callbacks and value changes separately. |
| Style and layout | `visibility` can write `visibility` or `display`. Compare `gone` → `visible` and check stale `display:none`. The horizontal style can turn a progress ring into a bar. | 71 `outer-first` registrations. Swap `padding` and `background`, then repeat `padding`. Check offsets, paint area and hit target. | A property union loses modifier order, parent constraints and reset effects. Trace the winning branch at each boundary. |
| Value and default | `RangeSlider.values` supplies `start` and `value`. Compare both endpoints with `valueFrom` and `valueTo`. | `RangeSlider.value` and `valueRange` are distinct. Missing `progress` can select `indeterminate` on `LinearProgressIndicator`. | Check 0 versus omission, coincident thumbs, reversed input, stepping and accessible values. Keep errors separate from clamping. |
| Text and action | A switch can use its text as `content`. Compare label, hint and `contentDescription`. | `Switch.thumbContent` has an icon slot. `Checkbox.onCheckedChange=null` has a `shown-only` rule. Inspect the enclosing clickable row. | Compare visual and spoken labels, focus order, enabled action, parent handling, value after tap and recomposition. A drawn switch does not prove a callback ran. |
