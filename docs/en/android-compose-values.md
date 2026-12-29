English | [简体中文](../zh-CN/android-compose-values.md) | [한국어](../ko/android-compose-values.md)

# Compose UI · What sets the value on screen?

[SDK](android-compose-sdk.md) · [Overloads](android-compose-overloads.md) · [Switch replay](android-compose.md) · [Host](android-host.md)

Start at `AC02`. A switch can change color while its checked value stays fixed. Capture the Material version, enabled state, theme, override and frame before investigating a bad pixel. A color factory, the switch and its painted thumb are separate pieces of evidence. All cases below remain **unverified** on an application.

2026-12-29 · [dui `7b37090318ef917400ed11a9585b4f8324a834e1`](https://github.com/de-novo/dui/commit/7b37090318ef917400ed11a9585b4f8324a834e1) · [1.13.1, 1.5.0](../evidence/android/compose/modules.tsv) · [Kotlin](../evidence/android/compose/sources.tsv) · [SwitchDefaults](https://developer.android.com/reference/kotlin/androidx/compose/material3/SwitchDefaults) · [ColorScheme](https://developer.android.com/reference/kotlin/androidx/compose/material3/ColorScheme)

## Trace a switch through the tables

[`members.tsv`](../evidence/android/compose-values/members.tsv) · [`declarations.tsv`](../evidence/android/compose-values/declarations.tsv) · [`inputs.tsv`](../evidence/android/compose-values/inputs.tsv) · [`positions.tsv`](../evidence/android/compose-values/positions.tsv) · [`cases.tsv`](../evidence/android/compose-values/cases.tsv) · [`ranges.tsv`](../evidence/android/compose-values/ranges.tsv)

Rows start at 2 after the header. Positions start at 0. Use `module`, `binary`, `jvmName` and `descriptor` together. The `prior` column points to [an earlier JVM member](../evidence/android/compose/abi.tsv). Keep an unresolved overload open until the project compiler identifies the call.

| Member → declaration | What to compare |
| --- | --- |
| `1764 → 669` · `CM1768` | The no-argument factory reads the theme. Record its resolved colors in both schemes. |
| `1765 → 670` · `CM1769` | The other overload has 16 defaults. Change only `checkedThumbColor`. Compare the other 15 independently. Compare a transparent border with a missing border. |
| `CS0794` · 344, 368–465, 566–614 | Cross enabled and checked. Inspect thumb, track, border and icon separately. For the disabled checked thumb follow opacity through composition over the surface. A color alone cannot establish that an icon was supplied. |
| `CS0670` · `248` | The other Material package has a separate factory. Compare its own parameters and state reads before mapping roles across packages. |

## Follow the value, including what the caller omitted

[`dui.tsv`](../evidence/android/compose-values/dui.tsv) · [`compatibility.tsv`](../evidence/android/compose-values/compatibility.tsv) · [`legacy-inputs.tsv`](../evidence/android/compose-values/legacy-inputs.tsv)

Read the 6860 class files in the 15 stable archives. Consider public methods on the 4805 public `androidx.compose` classes when they carry `@Composable`, mention `Composer` in the descriptor or return exactly `Modifier`. The 2252 results include the [1018 previous entries](../evidence/android/compose/reverse.tsv). Ordinary getters, fields, application code and other dependencies fall outside this query.

| Additional JVM rows | Reading rule |
| --- | --- |
| 792 · `composable` | Value-producing methods. 228 have a previous member, 564 lack that link. Preserve functions that return another function. Its arguments can change the displayed value later. |
| 23 · `modifier` + 18 · `delegation` | Of the additional `Modifier` paths, 16 reuse `then` and 2 reuse `animateEnterExit` or `animateItem`. Keep the dispatch receiver distinct from the extension receiver. |
| 23 · `suffixed` + 34 · `invoke` | The suffixed methods lead to internal declarations including date colors and elevation. Keep the function invocations as binary evidence only. |
| 344 · `compatibility.tsv` | Trace 157 default helpers by signature prefix (146), interface (8) or value wrapper (3). Keep 31 accessors and 12 annotation carriers separate. For 144 deprecated synthetic methods, retain 1212 source inputs and nearby `HIDDEN` markers for binary comparison. Check availability independently. |

Across 856 bindings, the 841 distinct declaration locations in 224 files include 3 already covered by overloads. Of the new 838, the source spells out `public` on 689 and `internal` on 124. Inspect the enclosing types for the 18 without an access word and the 7 overrides. Check receiver scope, version, opt-in, deprecation and compiler availability even for a public declaration.

Match the source file, function or property name, arity and available local names. `basis` records a single candidate (686), a bytecode line near the header (115), an abstract method with an alternative override (39) or an inherited interface method (16). `firstLines` can include inlined code. `sameOwnerRows` lists name leads only. For a compatibility entry, follow `candidates` to the other member before choosing an input.

| Position | How to read it |
| --- | --- |
| 3834 · JVM | 1807 inputs, 79 extension receivers, 18 dispatch receivers, 812 composer positions and 1118 trailing slots. Repeated bindings retain their own register positions. |
| 1792 · Kotlin | 1338 have a default expression. Of 98 outer `?` markers, 69 default to `null`, 19 have another default and 10 have none. The 5 nullable return markers belong to callback results. Keep omission, explicit null and a supplied value separate. |
| `typeHead` · `operand` | These are syntax clues. For example, all 73 `J` results in these bindings lead to `Color`, while the 7 `F` results split into 4 `Dp` and 3 `Float`. Keep the source and unit with the binary name. A default call needs its arguments and environment. |

## Screen comparisons

[State](https://developer.android.com/develop/ui/compose/state) · [Insets](https://developer.android.com/develop/ui/compose/system/insets-ui) · [Lists](https://developer.android.com/develop/ui/compose/lists) · [Pager](https://developer.android.com/develop/ui/compose/layouts/pager) · [Slider](https://developer.android.com/develop/ui/compose/components/slider) · [Animation](https://developer.android.com/develop/ui/compose/animation/value-based) · [Kotlin](https://kotlinlang.org/docs/inline-classes.html) · [BlurredEdgeTreatment](https://developer.android.com/reference/kotlin/androidx/compose/ui/draw/BlurredEdgeTreatment)

Each declaration has one starting case. The counts describe source positions. The last case tests an indirect path. Freeze the build and initial state, change one input and record the expected difference and what must stay fixed.

| Case | Declarations | Input → independent comparison |
| --- | --- | --- |
| CV01 | 5 | Run the switch comparison above in light and dark themes. With activation disabled, check both state and available actions after a tap. |
| CV02 | 52 | Open and dismiss the keyboard. Compare `safeDrawing` with the union of bars, keyboard and cutout. Measure padding already consumed by parents and the last visible baseline. |
| CV03 | 39 | Distinguish lazy list rows 96–98. Scroll, insert before the first visible key and restore. Test pager offsets −0.5, 0, 0.5 separately from the snap threshold 0–1, default 0.5. Record page and offset after settling. |
| CV04 | 24 | For rows 656–657 start at 0 or 0–1 on a 0–1 track with `steps` = 0. Compare continuous and discrete moves, equal endpoints and reversed input. Test −1 separately at the rejecting call. Record thumb positions and announced range. |
| CV05 | 40 | Compare no selection with years 1900 and 2100, then adjacent excluded dates. At 00:00 and 23:59 change locale and clock format. Preserve the selected instant and compare displayed month, day and period. |
| CV06 | 26 | Switch locale and density with the same resource ID. Compare the formatted text, selected image, intrinsic size and vector tint. Repeat with a missing resource and preserve the actual failure. |
| CV07 | 74 | Compare empty text with a prefilled field, initially selected at the end in row 124. Edit, restore and raise font scale. Compare caret, selection, baseline, trailing icon and available editing actions. Keep protected text out of the record. |
| CV08 | 24 | Pass a known scheme background and a distinct unmatched color to row 416. Change the local content color while keeping the background fixed. Inspect the inherited value and final foreground separately. |
| CV09 | 47 | Reverse a target in flight. Record initial, intermediate, interruption and settled frames, their clock and the latest requested target. Keep callback completion separate from paint. |
| CV10 | 25 | Constrain a box, reverse the modifier order and then change alignment. Compare child and layer bounds, clipping and hit region after each change. Check a second frame after removing the layer. |
| CV11 | 22 | Press and cancel, then press and release. Compare the state read in row 90 with feedback, accessibility focus and activation count. A cancelled press should leave no latched action. |
| CV12 | 36 | Start settled. At low speed drag just below, at and above the default 56 dp threshold in both directions. Repeat after a density change. Compare dismissal, position and the next action independently of velocity overrides. |
| CV13 | 92 | Use short and tall sheet content with and without the partial state. Inspect reachable anchors after measurement, scrim coverage, back dismissal and focus restoration. |
| CV14 | 73 | From the hidden tooltip in row 766, compare show, dismissal and competing anchors. For rows 449–450 sample the menu button functions at progress 0, 0.5 and 1. Record the container and icon independently. |
| CV15 | 262 | Hold selection fixed. Change enabled, pressed and focused states in isolation and together. Compare the supplied shape, actual outline, shadow, contrast, role and tap target. Repeat with a multi-line label. |
| CV16 | — | For helper rows 2076, 2078, 2080 compare `BlurredEdgeTreatment` with its underlying `Shape`. Compare omitted, rectangular and unbounded edges with a contrasting neighbor. Sample the inside and outside of the clip. Record device API and radius. |

For every case, keep the declared input, effective app value and time, [model destination](mobile-model.md), drawn frame and independent reference separate. Keep the original unit and source with any missing conversion. A declaration or a screenshot alone cannot prove a transition.
