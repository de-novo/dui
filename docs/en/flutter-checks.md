English | [简体中文](../zh-CN/flutter-checks.md) | [한국어](../ko/flutter-checks.md)

# Flutter constructor contracts

[All SDK checks and non-constructor failures](flutter-guards.md)

[Local controls, source paths and exception triggers](flutter-predicates.md)

Use the [widget index](flutter-widget-checks.md) or [engine and framework index](flutter-sdk-checks.md) to find an exact constructor, then use the family below and [boundary and exception cases](flutter-guard-cases.md). Follow [argument forwarding](flutter-values.md) and [callback signatures](flutter-callables.md) separately. These are test design results for [#2033](https://github.com/de-novo/dui/issues/2033). All behavioral runs remain unverified.

## Scope and independent recount

Revisited 714 resolved units at the [declaration pin](flutter-declarations.md) with Dart 3.14.4 and analyzer 14.8.0. Matched every one of the 23,623 formal parameter records by source location, base element and type display. Traverse assertion and throw expressions under each enclosing declaration, including closures. Source file, line and column identify a site. The three `dart:ui` files containing tracked constructor checks were byte-identical to their engine sources. Keep the analyzer limitations in the pinned review.

| Nearest recorded declaration | `assert` | `throw` |
| --- | --- | --- |
| `dart-constructor` | 998 | 59 |
| `dart-method` | 2115 | 237 |
| `dart-getter` | 112 | 50 |
| `dart-setter` | 115 | 6 |
| `dart-function` | 77 | 28 |
| `dart-library-getter` | 1 | 3 |
| `dart-library-setter` | 1 | 1 |
| Outside the snapshot keys | 2392 | 234 |
| Σ | 5,811 | 618 |

Of 2,132 explicit snapshot constructors, 468 contain assertions and 39 contain throws. Their union is 492. The remaining 1,640 have neither locally recorded form. Constraints may come from super calls, field initialization, setters, builders, later rendering, platform bindings or data. A local count cannot establish an unconstrained domain.

Of 998 assertions, 882 occur in initializers and 116 in statements. 554 mention one distinct local parameter, 371 mention several and 73 have no direct reference to one. Of the statements, 5 are nested in another assertion and 1 is inside the [deferred separator builder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L317). Preserve nesting and trigger. A [Dart assertion](https://dart.dev/language/error-handling#assert) can be disabled. Constant evaluation, enabled assertions, ordinary runtime checks and release behavior are separate observations.

## A test family for every condition

Group identical analyzer AST condition displays at this revision, then assign one primary test family by the risk to examine. Keep every occurrence and preserve the full expression. The 614 distinct forms include 438 singletons and 176 repeated forms. The most frequent appears 28 times and checks a nullable elevation against a nonnegative minimum. Shared syntax does not imply identical defaults or effects.

Each row counts distinct forms, sites, distinct constructors within that family, and sites directly referencing at least one local parameter. Constructors can span families. Examples link to the precise check.

| Family | Forms | Sites | Constructors | Direct | Example | Test design |
| --- | --- | --- | --- | --- | --- | --- |
| `positive` | 49 | 121 | 72 | 120 | [`CupertinoSlider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L90) | Negative, 0 and a positive value. Repeat with omission and null if permitted. |
| `nonnegative` | 95 | 198 | 113 | 198 | [`ActionChip.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_chip.dart#L125) | Include both signed zeros for doubles. Check whether a valid zero hides paint or preserves a hairline. |
| `bound` | 64 | 93 | 64 | 93 | [`Stepper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L233) | Exercise fixed limits, nonzero requirements, masks and exceptional sentinel values separately. |
| `finite` | 11 | 15 | 8 | 13 | [`TextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L514) | Compare both infinities and NaN independently. A one-sided test need not exclude both infinities. |
| `relation` | 39 | 57 | 41 | 56 | [`RangeSlider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L178) | Make inputs equal, reverse them, then move just one endpoint. Include sign and derived constraints. |
| `count` | 28 | 39 | 33 | 37 | [`DataTable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L503) | Empty, minimum, mismatched lengths, duplicates, missing keys and one violating member. |
| `index` | 18 | 20 | 19 | 20 | [`DropdownButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1022) | First, last, past end, absent, one match and multiple equal matches. |
| `geometry` | 15 | 28 | 20 | 28 | [`DragUpdateDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/drag_details.dart#L128) | Component validity, orthogonal axes, uniform edges, dimensions and coupled deltas. |
| `date` | 26 | 32 | 10 | 26 | [`CupertinoDatePicker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L361) | Time source, inclusive dates, interval divisibility, enabled modes, selection predicate and duration units. |
| `text` | 25 | 30 | 20 | 23 | [`RenderEditable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L348) | Try empty content, code units, graphemes, special placeholders, locale tags, and ranges after editing. |
| `choice` | 71 | 106 | 79 | 106 | [`ReorderableListView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/reorderable_list.dart#L128) | Try every permitted subset of alternatives, including neither and both as negative controls where invalid. |
| `needs` | 59 | 89 | 66 | 88 | [`RawAutocomplete.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L192) | Remove each prerequisite or companion independently and verify the inverse dependency separately. |
| `mode` | 55 | 98 | 73 | 93 | [`Visibility.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L257) | Toggle related flags or enum variants singly and together. Include an unreachable or explicitly rejected branch. |
| `helper` | 13 | 17 | 15 | 15 | [`SliverList.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L317) | Follow the validator or builder to its own branch, input and evaluation time. |
| `lifetime` | 10 | 12 | 9 | 5 | [`DisposableBuildContext.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/disposable_build_context.dart#L33) | Check mounted, disposed, owned, registered and platform-dependent states. |
| `debug` | 36 | 43 | 33 | 4 | [`InkSparkle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L165) | Keep diagnostics, allocation tracing, bookkeeping and test-only initialization apart from allowed public values. |
| Σ | 614 | 998 | — | 925 | — | — |

Keep logical grouping. Splitting just the outer conjunctions and disjunctions recursively gives 1,726 terms. They can be short-circuited or repeated. For each relevant term vary only that term where feasible, hold earlier predicates in the state needed to reach it, then test the complete expression. Record an unreachable combination instead of pretending to exercise it.
