English | [简体中文](../zh-CN/android-compose-overloads.md) | [한국어](../ko/android-compose-overloads.md)

# Compose UI · Overloads, receivers and omitted inputs

[SDK owners](android-compose-sdk.md) · [Screen comparisons](android-compose.md) · [Host](android-host.md) · [Inputs](android-inputs.md) · [Value sources](android-compose-values.md)

**Which `clickable` did the app call?** Start with the project’s dependency and exact descriptor. In `CM0184`, `interactionSource` can be omitted and defaults to `null`. In `CM0183` both `interactionSource` and `indication` are nullable and have no local default. Keep the two call sites separate. Check the indication source, held state, focus, role and next action before and after disabling.

[dui `79667a7f22bc4a9958acbbdba13e1ba8be7f91bf`](https://github.com/de-novo/dui/commit/79667a7f22bc4a9958acbbdba13e1ba8be7f91bf) · [Android artifacts](../evidence/android/compose/modules.tsv) · [ABI](../evidence/android/compose/abi.tsv) · [Kotlin](../evidence/android/compose/sources.tsv) · [`dui.tsv`](../evidence/android/compose-overloads/dui.tsv)

[`members.tsv`](../evidence/android/compose-overloads/members.tsv) · [`positions.tsv`](../evidence/android/compose-overloads/positions.tsv) · [`declarations.tsv`](../evidence/android/compose-overloads/declarations.tsv) · [`slots.tsv`](../evidence/android/compose-overloads/slots.tsv) · [`delegates.tsv`](../evidence/android/compose-overloads/delegates.tsv)

## Find the correct source position

Read the 1018 [reverse entries](../evidence/android/compose/reverse.tsv) in the 15 stable Android archives (1.13.1 and Material 3 version 1.5.0). These are the two shapes selected in the previous pass. There are 580 composable-shaped calls and 438 modifier-shaped calls. 11 modifiers also carry `@Composable`. Preserve both facts. The host pins and the other prereleases are separate [editions](android-compose-sdk.md).

| Step | Scope | Evidence and limit |
| --- | --- | --- |
| `member` | 1018 | Keep the binary owner and JVM descriptor. 846 have one candidate after checking shape and available names. 130 use a source line clue, 36 distinguish an abstract declaration, 5 compare function-parameter shape and 1 uses the default implementation helper. |
| `declarationRow` | 977 | 977 direct declarations, 40 forwarded entries across 69 delegation steps and `CM2111` mapping back to `CM2109`. Check the source owner’s visibility, opt-in requirements and override chain before treating any candidate as callable. |
| `position` | 7754 | 5488 source argument occurrences, 455 extension receivers, 1 dispatch slot, 591 composer positions and 1219 following slots. 624 lack a matching local name, including 83 source occurrences. Keep these gaps. |
| `ordinal` | 5443 | 3367 positions have a local default, including 708 explicit `null` defaults. 2076 have no local default, including 4 variable-length arguments. An override can inherit defaults. Check the declaration actually selected by Kotlin. |
| `question` | 988 | 974 outer question marks include 187 positions without a local default. In 12 other positions the mark applies to a callback result, in 2 to a variable argument element. No mark on a generic type gives no guarantee about a substitution. |

Table lines start at 1 with the header. Positions and ordinals start at 0. `first` and `through` bound the declaration’s parameter list or a slot, inclusive. `-` is absent or inapplicable. `defaultKind` records syntax. A named operand identifies a reference or callee. Evaluate the value in the app. In 1374 direct positions with defaults a JVM `Nullable` marker appears without a final question mark in the source type. A binary marker alone cannot grant explicit `null` at the call site.

`CM0556` forwards `weight` to `CM0551`. Compare the `ColumnScope` declaration `CM0547` with `RowScope` `CM0687`. Test 0 and a positive weight, omitted `fill` (true) and false. Inspect the remaining main-axis space and siblings. 28 previously missing name hits and 8 incidental hits come from delegated flows. 4 more delegated calls forward a width or height fraction.

[Functions](https://kotlinlang.org/docs/functions.html) · [Delegation](https://kotlinlang.org/docs/delegation.html) · [JVM local variables](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html#jvms-4.7.13) · [Composable](https://developer.android.com/reference/kotlin/androidx/compose/runtime/Composable) · [Modifiers](https://developer.android.com/develop/ui/compose/modifiers)

## Choose a screen comparison

[`unlinked.tsv`](../evidence/android/compose-overloads/unlinked.tsv) · [`scenarios.tsv`](../evidence/android/compose-overloads/scenarios.tsv) · [`ranges.tsv`](../evidence/android/compose-overloads/ranges.tsv) · [Review](../evidence/android/compose/review.tsv) · [Trials](android-compose.md)

Among the 258 entries with no earlier route clue, reserve the 8 inspection or test leads first. That leaves 131 internal declarations, 113 explicit public candidates, 3 without an explicit visibility modifier, 2 overrides and 1 dispatch helper. Keep the 131 tied to the previous screen groups and inspect their callers. The table below places the other 127, including helpers. None is a new support verdict.

| Case | Entries | What to vary and record |
| --- | --- | --- |
| [OC01](https://developer.android.com/develop/ui/compose/graphics/draw/modifiers) | 5 | `Canvas` with a description (`CM0181`) and without (`CM0182`). Keep drawing fixed, change bounds, then omit the content draw in a separate comparison. Check pixels and semantics separately. |
| [OC02](https://developer.android.com/develop/ui/compose/touch-input/pointer-input/tap-and-press) | 13 | Reverse padding and `clickable`. Press just inside and outside the padded edge. Compare bounds, feedback, long press, disabled state and selection owner. |
| [OC03](https://developer.android.com/develop/ui/compose/accessibility/merging-clearing) | 4 | Compare separate, merged and cleared descendants. `mergeDescendants` defaults to false. For `progressSemantics` compare indeterminate with 0–1, 0 steps and values beyond the range. Keep exposed progress and fill pixels separate. |
| [OC04](https://developer.android.com/develop/ui/compose/migrate/interoperability-apis/views-in-compose) | 4 | `AndroidView` has a short overload and a reuse-capable one. Compare omitted `onReset` (`null`) with a callback. Scroll out and back, then remove. Track creation, reset, update, release and surface bounds. A surface handle alone supplies no pixels. |
| OC05 | 15 | Compare selection, transfer accepted or refused, handwriting and the text menu. Check cursor, selection geometry, next action and the platform input boundary. |
| [OC06](https://developer.android.com/develop/ui/compose/touch-input/focus/change-focus-behavior) | 16 | Leave a focus group, remove the focused item and re-enter. Check fallback target, scroll request, highlight and keyboard action. |
| [OC07](https://developer.android.com/develop/ui/compose/touch-input/pointer-input/scroll) | 12 | At a nested scroll boundary compare consumed displacement, parent motion, cancellation and settled offset. Include rotary input only where present. |
| [OC08](https://developer.android.com/develop/ui/compose/graphics/draw/overview) | 4 | Transform a vector group. Keep path, clip, transform origin and animated property distinct. |
| [OC09](https://developer.android.com/develop/ui/compose/lists) | 4 | Reorder keyed items and scroll. Distinguish item index, persistent key, retained item and visible bounds. |
| OC10 | 7 | Compare Material drawer, navigation, chip and backdrop states. Record scrim, selected item, focus and back behavior before consulting Material 3 equivalents. |
| OC11 | 4 | Release a pull below and beyond threshold. Keep displacement, scaling, refresh callback and the refreshing state separate. |
| OC12 | 10 | Reverse the modifier chain and replace its local provider. Recheck size, drawing order and action region. Preserve keys and receiver scope. |
| OC13 | 8 | Clip a child, then reveal it. Compare placement, global bounds and the visibility callback. `CM2331` defaults to 0 ms and a visible fraction of 1. |
| OC14 | 7 | For system gesture regions and sensitive content check OS eligibility and capture policy. Keep protected content unavailable if the reference cannot expose it. |
| OC15 | 4 | Defer sound, wake and frame-rate preferences unless the selected case depends on them. No timing benchmark or visual credit. |
| OC16 | 10 | Separate the 8 earlier tool leads plus `Wrap` and `toolingGraphicsLayer`. Compare the real screen without preview wrappers before counting controls. |

These are static candidates from Kotlin source spelling, compiled positions and the recorded versions. The project compiler must confirm overload choice. Repeat the selected input after theme and font-scale changes. A matching name, descriptor or callback cannot establish runtime delivery, conversion, drawing, independent comparison or regression. All remain unverified here.
