English | [简体中文](../zh-CN/flutter-arguments.md) | [한국어](../ko/flutter-arguments.md)

# Flutter declaration and argument lookup

[Per-position defaults, null checks and domains](flutter-input-paths.md)

[Find any widget by name](flutter-widget-lookup.md) · [Trace an input](flutter-widget-counts.md) · [Lookup cases](flutter-widget-comparisons.md)

[Values and forwarding](flutter-values.md) · [Setters and checked reads](flutter-argument-access.md) · [Enums](flutter-enums.md) · [Missing constructors](flutter-construction.md) · [Scenarios](flutter-argument-cases.md)

Look up the declaring library first. For example, open [Material A–C](flutter-args-material-a-c.md), find `AlertDialog.adaptive` and read `n insetPadding EdgeInsets →∅`. The caller may omit the named argument. Explicit null fails the caller's type. The selected target accepts omission with no default expression. Continue to the [effective behavior](flutter-values.md) before predicting any padding.

## Find a declaration

Use the source group in the [file inventory](flutter-areas.md). Sort the declaring type or top-level name alphabetically without case. `rendering 1` ends at `RenderDecoratedSliver` and `rendering 2` starts at `RenderEditable`. Constructor inputs are included in the inputs column. Defaults count expressions after forwarding. Checks include all rows, including those without arguments.

| Group | Declarations | Inputs | Constructor inputs | Defaults | `assert` | `throw` |
| --- | --- | --- | --- | --- | --- | --- |
| [`cupertino`](flutter-args-cupertino.md) | 303 | 1312 | 1014 | 321 | 127 | 2 |
| [`dart:ui`](flutter-args-dart-ui.md) | 526 | 1026 | 393 | 165 | 89 | 36 |
| [`foundation`](flutter-args-foundation.md) | 284 | 497 | 239 | 128 | 70 | 18 |
| [`gestures`](flutter-args-gestures.md) | 332 | 771 | 485 | 332 | 101 | 3 |
| [`material A–C`](flutter-args-material-a-c.md) | 271 | 1819 | 1295 | 176 | 81 | 0 |
| [`material D–I`](flutter-args-material-d-i.md) | 383 | 2126 | 1346 | 198 | 141 | 8 |
| [`material J–R`](flutter-args-material-j-r.md) | 407 | 1812 | 1035 | 224 | 133 | 3 |
| [`material S`](flutter-args-material-s.md) | 223 | 1352 | 798 | 154 | 100 | 5 |
| [`material T–Z`](flutter-args-material-t-z.md) | 198 | 1141 | 731 | 101 | 63 | 4 |
| [`animation · physics · scheduler · semantics · web · widget_previews`](flutter-args-others.md) | 397 | 550 | 300 | 65 | 171 | 17 |
| [`painting`](flutter-args-painting.md) | 725 | 1400 | 416 | 264 | 201 | 10 |
| [`rendering 1`](flutter-args-rendering-1.md) | 538 | 743 | 212 | 74 | 229 | 31 |
| [`rendering 2`](flutter-args-rendering-2.md) | 951 | 1480 | 471 | 219 | 491 | 17 |
| [`services`](flutter-args-services.md) | 529 | 738 | 258 | 99 | 133 | 31 |
| [`widgets A–D`](flutter-args-widgets-a-d.md) | 570 | 1131 | 706 | 178 | 153 | 29 |
| [`widgets E–K`](flutter-args-widgets-e-k.md) | 505 | 1307 | 921 | 285 | 192 | 13 |
| [`widgets L–P`](flutter-args-widgets-l-p.md) | 657 | 1391 | 691 | 251 | 224 | 16 |
| [`widgets Q–S`](flutter-args-widgets-q-s.md) | 1018 | 1974 | 1141 | 308 | 348 | 39 |
| [`widgets T–Z`](flutter-args-widgets-t-z.md) | 551 | 1053 | 516 | 134 | 144 | 43 |
| Σ | 9368 | 23623 | 12968 | 3676 | 3191 | 325 |

## How to read a row

| Mark | Meaning |
| --- | --- |
| `L340C3` | Line 340, column 3 at the start of a declaration, including annotations. The first declaration in each file and owner group links the exact SDK revision. Continue in that file through the next rows until a new link. |
| `C` · `F` · `M` · `T` · `S` | Generative constructor, factory, method, top-level function and library setter. The counts are 1990, 142, 7101, 133 and 2. [Member setters](flutter-callables.md) have a separate representation. |
| `a` · `x` · `s` · `p` · `t` · `d` · `u` | Suffixes in the kind column mark abstract, external, static method, protected, visible for testing, deprecated and owner outside the selected exports. Check inherited restrictions and target availability separately. |
| `N` · `P` · `n` · `p` | Required named 2632, required positional 7498, optional named 13358, optional positional 135. Read name then resolved display. Only names on named inputs are caller labels. A suffix `d` marks one of 179 directly deprecated inputs. |
| `F001` … `F334` | [Callback signature ID](flutter-signatures.md) after the expanded display. A preceding alias records the source type name. For class types any alias follows the display in parentheses. Compare origin and generic arguments before merging. |
| `=` · `↑=` · `→=` | Expression at this declaration, on a super parameter or at a factory target. Read a constant summary. `fn` names a function and `type` a type literal. Within a scalar value `→` leads from the symbolic name to the result. `U+000A` denotes a line feed. |
| `↑∅` · `→∅` · `?` | No expression after following a super parameter or factory target. A separate trailing `?` calls for the concrete implementation. A type suffix `?` belongs to the type. An optional ordinary input with no marker has implicit null here. |
| `a` · `t` · `!` · `+` | In the checks column these mark an assertion, a throw, nesting inside an assertion and a function expression on the ancestor path up to the nearest callable declaration. A top-level function body can supply that expression. Check actual control flow. The suffix gives line and column. |
| — | No recorded parameters or no local check in that column. A later setter, builder or platform boundary can still restrict values. |

## Reproduce the split

The original lists supply 12276 matching type displays. Another 10752 have no `type` key, with 8299 field formals and 2453 super formals. Of 595 different displays, 476 have a resolved alias, 20 more are function types and 99 other types include import prefixes or generic expansion. Keep the raw and resolved displays separately. All named and required flags match. In 539 field formals the stored name begins with an underscore that the caller label omits. Use the analyzer label, as in [`startHandle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L745).

1. At [`e0b3531b5`](https://github.com/de-novo/dui/tree/e0b3531b512c51ec42b6032ac60c48cf3f1a85b0), use the [reader and pin](flutter-declarations.md). Select every snapshot record containing `attributes.parameters`, even if empty. Of 9368 records in 645 files, 7508 have inputs, 1860 have none. Exclude the 23 `web` and 13 `widget_previews` records from mobile conclusions. Keep export, implementation selection, host support and the [analyzer limitations](flutter-index.md) as further filters.
2. Use file, declaration start and slot order. The 9323 distinct paths split into 9358 file and path pairs. The last 10 splits are unary and binary minus. Recompute the Dart 3.14.4 analyzer 14.8.0 formal parameter elements at 714 units. Match caller, token, name, kind, requiredness and display. Resolve defaults only after applying the [Dart parameter](https://dart.dev/language/functions) and [redirection](https://dart.dev/tools/diagnostics/default_value_in_redirecting_factory_constructor) rules.
3. Query `computeConstantValue` only for default expressions on the resulting parameter. `hasKnownValue` held for all 3676 expressions in this snapshot. Count 2176 primitives, 1354 constructed objects including enums, 65 lists, 7 maps, 3 sets, 64 function references, 6 type literals and 1 explicit null. Preserve references to named objects. Summaries omit implementation fields and cannot predict execution, active environment or resolved theme.
4. Apply the [local check traversal](flutter-checks.md) to the same declarations. 1817 contain a check. Of 3191 assertions, 43 nest inside another assertion. Of 325 throws, 166 are inside an assertion. Group by declaration and site. Test assertion-enabled paths independently of ordinary exception paths. The 509 assertions and 52 throws on zero-argument rows still matter.

These tables index the pinned reader. Inherited access, external libraries, [separate UI packages](flutter-packages.md), effective state and runtime-only facts require their own evidence. Follow a selected value into the [model comparison](flutter-traces.md) and keep unobserved output unverified.
