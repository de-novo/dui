English | [简体中文](../zh-CN/flutter-field-uses.md) | [한국어](../ko/flutter-field-uses.md)

# Flutter constructor inputs and field reads

[Consumer census](flutter-consumers.md) · [Registration paths](flutter-values.md) · [Field checks](flutter-field-review.md) · [Outside callers](flutter-sample-uses.md) · [Scenarios](flutter-use-scenarios.md)

For each of 12,968 formal inputs on 2,132 explicit public constructors, follow its parameter identity, the actual field written and the declarations that read the field. The original 12,398 rows omit 570 initializing formals. Keep the [argument supplement](flutter-arguments.md) separate. A missing registration, a missing read and a missing supplied argument have different causes.

## Follow the value

1. Start with an explicit formal. Follow initializing formals to the analyzer field, super formals to the corresponding formal and redirecting factories to matching named or positional parameters. Include field initializers and constructor calls when the supplied expression is the parameter itself. Stop revisiting the same parameter. This is the direct set.
2. Expand with expressions that reference the parameter as part of a value or nested call. Keep direct and expanded sets independently. The expanded set has 13,767 distinct argument and field pairs across 7,454 fields. A branch or callback may prevent a value from reaching any of them.
3. Read means a `B` reference excluding writes. For the secondary review, group by the final name of the enclosing SDK declaration. Use the following tests in order. The grouping is a reproducible filter for follow-up and cannot rule out an effect from a copy, comparison or diagnostic.

| Group | Last name or prefix | Fields with only these reads |
| --- | --- | --- |
| `equality` | `==`, `hashCode`, `compareTo` | 3 |
| `copy` | `copyWith`, `copyWithDefaults`, `merge`, `applyDefaults`, `lerp`, `lerpFrom`, `lerpTo`, `clone` | 5 |
| `diagnostics` | Prefixes `debug _debug toString describeForError` or exact `toDiagnosticsNode` | 116 |
| Several preceding groups | — | 30 |

Across the expanded set, 7,168 fields have another body read and 154 have only the reads grouped above. Of the other 132, 122 have neither an ordinary body read nor an assertion read or body write, 9 have an assertion reference and 1 has a body write. Of the [132 fields](flutter-field-review.md), 122 have an input in §notread§. They include the 9 with assertions and the one with a write. The other 10 have inputs that also reach fields with reads.

## First matching path per input

| ID | Check | Inputs |
| --- | --- | --- |
| `base` | Another body read on a directly reached field | 11604 |
| `derived` | Another body read requiring expansion | 627 |
| `helper` | Only the grouped reads above, with a direct field witness | 181 |
| `aux` | Only the grouped reads above, via expansion | 14 |
| `notread` | Reached fields but no body read on any of them | 153 |
| `body` | No reached field, the formal itself has a body read | 335 |
| `via` | No reached field, a forwarded parameter has a body read | 46 |
| `assert` | Only an assertion use along this parameter path | 3 |
| `other` | No preceding evidence | 5 |

| Group | Σ | `base` | `derived` | `helper` | `aux` | `notread` | `body` | `via` | `assert` | `other` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `alias` | 7763 | 7495 | 5 | 127 | 2 | 134 | 0 | 0 | 0 | 0 |
| `unclassified` | 4635 | 3548 | 622 | 47 | 12 | 17 | 335 | 46 | 3 | 5 |
| Reader | 12398 | 11043 | 627 | 174 | 14 | 151 | 335 | 46 | 3 | 5 |
| Supplement | 570 | 561 | 0 | 7 | 0 | 2 | 0 | 0 | 0 | 0 |
| All | 12968 | 11604 | 627 | 181 | 14 | 153 | 335 | 46 | 3 | 5 |

## Cross-check with registration

Use the [eight registration outcomes](flutter-values.md) as rows and the independent consumer check as columns. `name` is a receiver spelling match. It can coexist with a derived field, a read through a delegate or no field. `checked` reports a guard before reaching a field. It does not exclude other parameter reads.

| Group | Σ | `base` | `derived` | `helper` | `aux` | `notread` | `body` | `via` | `assert` | `other` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `name` | 4552 | 4370 | 116 | 16 | 0 | 23 | 23 | 4 | 0 | 0 |
| `declared` | 283 | 280 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 |
| `simple` | 199 | 199 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `derived` | 168 | 32 | 136 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `other-field` | 7404 | 6723 | 375 | 162 | 14 | 130 | 0 | 0 | 0 | 0 |
| `checked` | 34 | 0 | 0 | 0 | 0 | 0 | 31 | 0 | 3 | 0 |
| `other-use` | 323 | 0 | 0 | 0 | 0 | 0 | 281 | 42 | 0 | 0 |
| `no-ref` | 5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 5 |

The §assert§ and §other§ input groups are small enough to inspect directly. A constructor can reject an input, ignore it, be deprecated or be unavailable in this environment. Inspect the named branch before assigning relevance.

| ID | Constructor | Parameter | `G` |
| --- | --- | --- | --- |
| `other` | [`foundation.BitField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L18) | [`length`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L21) | — |
| `other` | [`foundation.BitField.filled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L23) | [`length`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L26) | — |
| `other` | [`foundation.BitField.filled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L23) | [`value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L26) | — |
| `assert` | [`material.AppBarThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L389) | [`color`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L393) | [414](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L414) |
| `other` | [`material.YearPicker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1380) | [`initialDate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) | — |
| `assert` | [`services.RestorationBucket.empty`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L505) | [`debugOwner`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L513) | [516](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L516) |
| `assert` | [`services.RestorationBucket.child`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L556) | [`debugOwner`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L567) | [574](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L574) |
| `other` | [`widgets.PlatformSelectableRegionContextMenu.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L29) | [`child`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L33) | — |

## What the exceptions mean

| Owner | Check |
| --- | --- |
| [`BitField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/bitfield.dart#L24) | Keep the active import arm. The [IO implementation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L13) binds length and derives bits in the filled constructor. The alternative signature is a separate identity. Do not transfer its missing reads to the IO branch. |
| [`YearPicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) | The deprecated input no longer supplies the selected month. Check `selectedDate`, then distinguish year selection and the callback value from `CalendarDatePicker` initialization. |
| [`PlatformSelectableRegionContextMenu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62) | This IO implementation throws from `build`. Preserve its conditional availability even when a child argument is present. |
| [`AppBarThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L414) | Here `color` participates in the assertion and the field is initialized by `backgroundColor`. The [wrapper](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L90) and [`copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L496) have explicit fallbacks to `color`. Keep these three operations distinct. |
| [`RestorationBucket`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L515) | Both constructors assign the debug owner inside an assertion. Check restoration data independently of that debug-only assignment. |
