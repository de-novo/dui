English | [简体中文](../zh-CN/flutter-widget-runs.md) | [한국어](../ko/flutter-widget-runs.md)

# Flutter widget scenarios by constructor

[Original cases](flutter-scenario-index.md) · [Positions and controls](flutter-widget-roles.md) · [Owners](flutter-widget-lookup.md) · [Evidence](flutter-evidence.md) · [Missing combinations](flutter-widget-contrasts.md)

[dui `f1aecd399`](https://github.com/de-novo/dui/tree/f1aecd399f296d194e25daf5c8d3be574d48ecd4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

`WC` and the five digits of a [source ID](flutter-records.md) identify one entry in this supplement. Follow each public constructor to its actual input positions. `WC45295` identifies the [framework-created scope](flutter-widget-widgets-q-s-runs.md#wc45295) by class. Exclude it from the `TEU` table. Different constructors of one class share a question. Run them independently. This register is separate from the original `849` cases.

## Reconciliation and remaining direct evidence

The `551` types include `544` concrete widgets and `7` companions. The `697` entries include `689` widget constructors, `7` companion constructors and one scope without a public constructor. Across the `696` constructors, `651` have a direct expression in test or example source, `35` only in the library and `10` in none of these. The scenarios are proposed. No widget, test or application ran for this analysis.

Direct expressions total `74072`, split between `62782` in tests, `8033` in examples and `3257` in the SDK. They contain `127784` argument supplies including `542` literal nulls. Across `7526` formal positions, `4808` have a test or example supply and `668` more have only library supplies. The remaining `2050` positions include `20` required and `2030` optional. All `20` required gaps belong to the following constructors. Use a legal call for each before probing the individual omissions.

| Case | No direct expression | Required | All inputs |
| --- | --- | --- | --- |
| [`WC02406`](flutter-widget-cupertino-runs.md#wc02406) | `cupertino.CupertinoAdaptiveTextSelectionToolbar.selectable` | `onCopy,onSelectAll,selectionGeometry,anchors` | 5 |
| [`WC08281`](flutter-widget-material-a-c-runs.md#wc08281) | `material.AdaptiveTextSelectionToolbar.selectable` | `onCopy,onSelectAll,onShare,selectionGeometry,anchors` | 6 |
| [`WC25094`](flutter-widget-material-s-runs.md#wc25094) | `material.SearchDelegate.new` | `-` | 7 |
| [`WC42736`](flutter-widget-widgets-l-p-runs.md#wc42736) | `widgets.OverlayPortal.targetsRootOverlay` | `controller,overlayChildBuilder` | 4 |
| [`WC45704`](flutter-widget-widgets-slivers-runs.md#wc45704) | `widgets.SliverGrid.extent` | `maxCrossAxisExtent` | 6 |
| [`WC45924`](flutter-widget-widgets-slivers-runs.md#wc45924) | `widgets.SliverPrototypeExtentList.list` | `children,prototypeItem` | 6 |
| [`WC38428`](flutter-widget-widgets-slivers-runs.md#wc38428) | `widgets.SliverSemantics.fromProperties` | `properties` | 8 |
| [`WC45663`](flutter-widget-widgets-slivers-runs.md#wc45663) | `widgets.SliverVariedExtentList.builder` | `itemBuilder,itemExtentBuilder` | 8 |
| [`WC45672`](flutter-widget-widgets-slivers-runs.md#wc45672) | `widgets.SliverVariedExtentList.list` | `children,itemExtentBuilder` | 6 |
| [`WC41560`](flutter-widget-widgets-slivers-runs.md#wc41560) | `widgets.SliverVisibility.maintain` | `sliver` | 4 |

`SearchDelegate` is abstract. Use a concrete subclass and track its superclass arguments separately. For `selectable`, `targetsRootOverlay` and sliver variants keep the exact constructor ID even when another constructor reaches similar fields. For the scope, start from `SelectableRegion`. A missing direct expression says nothing about runtime support.

<a id="no-supply"></a>

## A missing supply and a literal null require different controls

At [dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3) the [argument lookup](flutter-widget-roles.md#lookup) identifies 535 constructor entries with at least one missing supply. The 10 above account for 60 positions. The other 1,990 positions have an actual omission to start from. Of the 2,050 missing supplies, 20 are required, 557 have an identified default and 1,473 have an implicit or forwarded null. Start with a complete legal call matching the actual project. Change only the selected argument, then follow its own `check` and the state of its recipient.

| Entry | Minimum screen comparison |
| --- | --- |
| [`WC02406`](flutter-widget-cupertino-runs.md#wc02406) · [`WC08281`](flutter-widget-material-a-c-runs.md#wc08281) | Use valid [selection geometry](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L308), copy and select-all callbacks and a primary anchor. Move the anchor. Compare collapsed, expanded and empty content. [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/adaptive_text_selection_toolbar.dart#L147) passes no share callback. For [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart#L157) supply null first, then a callback. In this pin only Android with a noncollapsed selection can add share here. Check [order](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L333) without sharing. |
| [`WC25094`](flutter-widget-material-s-runs.md#wc25094) | Use a concrete delegate. Enter a query, open suggestions and show a result. Compare [field style and decoration theme](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search.dart#L154) separately. Supplying both is a debug rejection. |
| [`WC42736`](flutter-widget-widgets-l-p-runs.md#wc42736) | Use a controller and a builder with a marked child between nested overlays. Show, hide and remove the owner. Verify paint, hit and semantic ownership in the [root overlay](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L1902). Retain the deprecated variant as its own case. |
| [`WC45704`](flutter-widget-widgets-slivers-runs.md#wc45704) | For [maximum width 100](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L823), cross spacing 10 and enough children, move width from 220 to 221. The [column count](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L502) changes from 2 to 3. Trace [`sdk45704.2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L825) through `fr2963` and `fr3617` independently. Keep the debug rejection at 0 separate. |
| [`WC45924`](flutter-widget-widgets-slivers-runs.md#wc45924) | Keep the list and change only [prototype height](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_prototype_extent_list.dart#L143) from 32 to 48. Compare child extents, scroll limits, the first clipped row and the next accessible item. |
| [`WC38428`](flutter-widget-widgets-slivers-runs.md#wc38428) | Provide [semantics properties](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4515) and a visible sliver. Change the label, then block user actions. Check the exposed node, actual semantic delivery and pointer access separately. |
| [`WC45663`](flutter-widget-widgets-slivers-runs.md#wc45663) · [`WC45672`](flutter-widget-widgets-slivers-runs.md#wc45672) | Use the same three records via [builder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L625) with a finite count and [list](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L654). Return extents 32, 48, 64 by index. Expect starts at 0, 32, 80 in an unpadded vertical list. Scroll through 80 and change the middle extent. Compare visible identity, cache and hits. |
| [`WC41560`](flutter-widget-widgets-slivers-runs.md#wc41560) | Toggle visibility on a stateful, interactive sliver. The [maintain variant](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L588) requests retention of state, animation, size, semantics and interactivity. Compare all five and paint after hiding and restoring. |

Position evidence separates 5,390 with expressions but no literal null (`expression`), 84 with both (`both`), 2 with null literals only (`onlyNull`) and 2,050 with no supply (`absent`). An expression can still evaluate to null. Among the supplied positions, 4,446 also have an omission. Check the two cases with explicit null alone.

| Input | Proposed comparison |
| --- | --- |
| [`sdk26851.27`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L139) · `TextFormField.maxLines` | 147 omissions, 2 nulls. Compare default 1, explicit 1, 2 and null at fixed width with a wrapping string. Separate [debug guards](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L196) for 0, minimum lines, expansion and obscured text. Follow `fr2270` and inspect height, clipping and caret movement. |
| [`sdk39258.10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L112) · `Dismissible.resizeDuration` | 8 omissions, 3 nulls. After a confirmed dismissal compare the default 300 ms with null and 150 ms. Check [whether resizing starts](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L576), perpendicular extent, callback timing and the next item's hit target. There is no matched style receiver for this input. |

## Coverage in this supplement

| Group | Types | `WC` | Inputs | `T` | `E` | `U` | Blocks | `testWidgets` | Supplied |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [`cupertino`](flutter-widget-cupertino-runs.md) | 58 | 81 | 904 | 3489 | 323 | 92 | 1426 | 3383 | 636 |
| [`material-a-c`](flutter-widget-material-a-c-runs.md) | 40 | 59 | 794 | 1238 | 526 | 52 | 941 | 1186 | 489 |
| [`material-d-i`](flutter-widget-material-d-i-runs.md) | 51 | 66 | 978 | 1991 | 325 | 117 | 1404 | 1902 | 719 |
| [`material-j-r`](flutter-widget-material-j-r-runs.md) | 46 | 53 | 814 | 8561 | 827 | 96 | 4614 | 8325 | 622 |
| [`material-s`](flutter-widget-material-s-runs.md) | 26 | 34 | 655 | 3144 | 644 | 23 | 2413 | 3018 | 449 |
| [`material-t-z`](flutter-widget-material-t-z-runs.md) | 26 | 28 | 416 | 2036 | 254 | 69 | 1309 | 1951 | 343 |
| [`widgets-a-b`](flutter-widget-widgets-a-b-runs.md) | 39 | 42 | 295 | 1875 | 109 | 256 | 1389 | 1777 | 220 |
| [`widgets-c-d`](flutter-widget-widgets-c-d-runs.md) | 40 | 42 | 232 | 12012 | 1203 | 494 | 6655 | 11331 | 193 |
| [`widgets-e-k`](flutter-widget-widgets-e-k-runs.md) | 48 | 66 | 762 | 3991 | 663 | 470 | 2403 | 3761 | 507 |
| [`widgets-l-p`](flutter-widget-widgets-l-p-runs.md) | 49 | 67 | 504 | 4061 | 394 | 577 | 2399 | 3805 | 380 |
| [`widgets-q-s`](flutter-widget-widgets-q-s-runs.md) | 59 | 68 | 476 | 8971 | 705 | 743 | 4635 | 8516 | 408 |
| [`widgets-slivers`](flutter-widget-widgets-slivers-runs.md) | 33 | 48 | 320 | 1273 | 112 | 37 | 523 | 1197 | 203 |
| [`widgets-t-z`](flutter-widget-widgets-t-z-runs.md) | 29 | 36 | 318 | 9886 | 1929 | 226 | 4842 | 9296 | 258 |
| `cupertino` · companions | 1 | 1 | 6 | 23 | 4 | 2 | 18 | 23 | 6 |
| `material-j-r` · companions | 2 | 2 | 28 | 117 | 7 | 1 | 44 | 111 | 26 |
| `material-s` · companions | 2 | 2 | 14 | 96 | 8 | 0 | 50 | 96 | 7 |
| `widgets-a-b` · companions | 1 | 1 | 7 | 9 | 0 | 1 | 9 | 0 | 7 |
| `widgets-e-k` · companions | 1 | 1 | 3 | 9 | 0 | 1 | 3 | 1 | 3 |

The unit of `T`, `E` and `U` is a resolved direct constructor expression in a test file, API example or SDK library. `Blocks` counts distinct enclosing `testWidgets` and `test` registrations. `testWidgets` counts expressions inside that registration type. `Supplied` counts distinct argument positions with a direct supply from any of the three sources. A single registration can include multiple calls or groups.

| `TEU` | `100` | `010` | `001` | `110` | `101` | `011` | `111` | `000` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| cupertino · `WC` | 9 | 1 | 6 | 30 | 16 | 0 | 19 | 1 |
| cupertino · `input` | 265 | 13 | 111 | 109 | 83 | 11 | 50 | 268 |
| material-a-c · `WC` | 12 | 0 | 4 | 20 | 12 | 0 | 10 | 1 |
| material-a-c · `input` | 252 | 6 | 62 | 70 | 61 | 1 | 37 | 305 |
| material-d-i · `WC` | 3 | 1 | 6 | 25 | 17 | 0 | 14 | 0 |
| material-d-i · `input` | 287 | 15 | 116 | 102 | 142 | 3 | 54 | 259 |
| material-j-r · `WC` | 3 | 0 | 4 | 25 | 15 | 0 | 8 | 0 |
| material-j-r · `input` | 273 | 12 | 79 | 103 | 123 | 3 | 55 | 194 |
| material-s · `WC` | 8 | 0 | 1 | 13 | 6 | 0 | 7 | 1 |
| material-s · `input` | 259 | 5 | 21 | 79 | 55 | 1 | 36 | 213 |
| material-t-z · `WC` | 2 | 0 | 1 | 7 | 12 | 0 | 6 | 0 |
| material-t-z · `input` | 122 | 0 | 50 | 48 | 81 | 4 | 38 | 73 |
| widgets-a-b · `WC` | 9 | 0 | 1 | 9 | 9 | 0 | 15 | 0 |
| widgets-a-b · `input` | 84 | 3 | 23 | 34 | 39 | 1 | 43 | 75 |
| widgets-c-d · `WC` | 4 | 0 | 1 | 6 | 15 | 0 | 16 | 0 |
| widgets-c-d · `input` | 52 | 0 | 13 | 19 | 58 | 0 | 51 | 39 |
| widgets-e-k · `WC` | 13 | 0 | 3 | 11 | 13 | 1 | 26 | 0 |
| widgets-e-k · `input` | 199 | 10 | 43 | 32 | 140 | 4 | 82 | 255 |
| widgets-l-p · `WC` | 3 | 0 | 5 | 6 | 23 | 0 | 29 | 1 |
| widgets-l-p · `input` | 115 | 3 | 55 | 22 | 104 | 0 | 81 | 124 |
| widgets-q-s · `WC` | 3 | 0 | 2 | 8 | 22 | 0 | 32 | 0 |
| widgets-q-s · `input` | 85 | 2 | 29 | 32 | 169 | 2 | 89 | 68 |
| widgets-slivers · `WC` | 9 | 0 | 1 | 16 | 7 | 0 | 9 | 6 |
| widgets-slivers · `input` | 120 | 2 | 6 | 31 | 25 | 0 | 19 | 117 |
| widgets-t-z · `WC` | 5 | 0 | 0 | 2 | 16 | 1 | 12 | 0 |
| widgets-t-z · `input` | 62 | 0 | 60 | 19 | 78 | 4 | 35 | 60 |

The three bits in `TEU` mean presence in that order. `010` is an example only, `011` includes the library as well. Count each constructor or position once across the eight groups. Include companions here. `000` leaves a direct evidence gap. Helpers, indirect factory paths, tear-offs, superclass forwarding and external apps can still use the API.

## Controls for each case

1. Freeze the app revision, SDK, target, host, fonts, assets, clock, seed, locale, direction and pixel ratio. Start at `390×844` logical pixels. Repeat at `1440×920` where applicable. Keep an initial snapshot before delivering an action.
2. Use the required list and [argument defaults](flutter-input-paths.md). For each position exercise one legal alternative from the [input map](flutter-widget-roles.md). Distinguish omission, supported null and explicit value. For every applicable local predicate run its pass and reject controls with all other requirements satisfied. Record assertion mode. A type error, a rejected constructor and an unavailable platform stop at different points.
3. Run the owner-specific change with fixed inputs. Save request, accepted value, first changed frame, stable result and a rebuild with the same key. Repeat with a fresh key. Inspect semantic role, name, value, bounds, actions and order before and after. For a non-interactive object test the nearest consumer and record if there is none.
4. Return to baseline between changes. Switch light to dark. Compare text scales `1.0` and `2.0`, then a nonlinear configuration with two reference sizes. Check direction independently. Inspect resolved foreground and background, contrast, line breaks, hit area and clipping. With no dependency, verify stability. Keep unavailable observations `unverified`.
5. Compare independent [official host evidence](flutter-host.md) with the exact declaration and event trace. Follow the [model conversion](flutter-conversion.md), shared `dui-layout` geometry and GPUI drawing separately. Preserve origin, parts, order, units, missing model concepts and drawing limits in the [comparison record](flutter-evidence.md). Repeat after reload and compare a fresh start. Keep unavailable native surfaces outside a positive result.

| Setup | Repeatable conditions |
| --- | --- |
| <a id="setup-control"></a> `control` | Bind a parent value and recorder. Run with and without accepting the requested change, then disable through the actual gate. |
| <a id="setup-input"></a> `input` | Set an independent focus target. Exercise pointer, keyboard and semantic activation, including cancellation. |
| <a id="setup-overlay"></a> `overlay` | Provide a navigator, overlay and named anchor. Trace insertion, focus, barriers, dismissal and return separately. |
| <a id="setup-edit"></a> `edit` | Use a synthetic document, focus, selection and action recorder. Distinguish framework editing from system services. |
| <a id="setup-clock"></a> `clock` | Control each animation or ticker. Capture fixed start, midpoint and terminal samples and reverse once. Avoid waiting for endless animations to settle. |
| <a id="setup-route"></a> `route` | Use a known initial stack and a result recorder. Capture a successful and a canceled transition, then test restoration separately. |
| <a id="setup-box"></a> `box` | Set a bounded parent with measured children. Compare tight and loose constraints, then a narrow case. Read layout before paint. |
| <a id="setup-scroll"></a> `scroll` | Use a finite viewport, stable keys and logged offsets. Separate user drag, programmatic movement, overscroll and idle. |
| <a id="setup-scope"></a> `scope` | Add a listening child and a non-listening sibling. Replace an ancestor with equal and unequal values, then remove it. |
| <a id="setup-view"></a> `view` | Fix the view, safe areas and device metrics. Change one metric at a time and record both the root and descendant values. |
| <a id="setup-sem"></a> `sem` | Capture separate semantics snapshots with identical bounds and pointer input. Compare node IDs only within the same tree lifetime. Treat platform announcements separately. |
| <a id="setup-debug"></a> `debug` | Pin assertions, build mode and inspector settings. Use a paired mode as a control. Record diagnostics by source location. |
| <a id="setup-asset"></a> `asset` | Use named local test bytes only. Separate key lookup, delivery, decoding, caching, layout and painting. Keep external requests unavailable. |
| <a id="setup-target"></a> `target` | Pin the target branch and host. Separate framework requests, test doubles and responses from independent platform output. Stop on an unsupported branch. |
| <a id="setup-desktop"></a> `desktop` | Keep the desktop target in the inventory. Check a desktop-specific surface only under its matching host. Exclude it from phone qualification. |

A theme example links a selected field and a resolved read in the SDK. The read may belong to a descendant or an inherited helper. Vary one field with all neighboring inputs fixed. Recheck a local override and an unaffected sibling. A read alone cannot establish precedence or a converted value.

## Reading the two evidence files

Resolve the sites in [source units](../evidence/flutter/3.50.4/sources.tsv). The [record method](flutter-record-fields.md) pins files, positions and hashes. Resolved AST calls cover `998` SDK test sources, `581` API example sources and `714` library units in the snapshot. Restrict the count to direct constructor targets. Match each supplied expression to its resolved parameter identity and independently compare the earlier reference positions. These inputs and tests were read without executing the app or tests. All scenarios here remain `unverified`.

| File and columns | Interpretation |
| --- | --- |
| `calls` · `case`, `id`, `path`, `class`, `group` | Match the [call table](../evidence/flutter/3.50.4/widget-forms.tsv). `group` means original `C` or `W` case. `inputs`, `required` and `conditions` give arity, required names and local constructor controls. |
| `test`, `example`, `sdk`, `widgetCalls` | Count call sites on the constructor row and actual supplies on the position row. `widgetCalls` restricts the test count to the nearest recognized `testWidgets` registration. |
| `shapes`, `registrations`, `externalArgs`, `allArgs` | Distinct sets of supplied positions, enclosing test registrations, positions supplied by tests or examples, and positions supplied by any source. Values do not enter the set comparison. |
| `testAt`, `exampleAt`, `sdkAt`, `testGiven`, `exampleGiven`, `sdkGiven` | One call site per source and its supplied argument ordinals in written order. Prefer a `testWidgets` block, then a `test` block, assertion and setup names, broader direct supply and earlier positions. A dash means unavailable or empty. |
| `context`, `block`, `blockWords` | `file` means outside a recognized registration. `blockWords` gives first occurrences of selected resolved `flutter_test` operations in that lexical block, including nested code. A nearby tap or expectation alone cannot identify its target or establish execution. |
| `inputs` · `input`, `name`, `check`, `omission`, `literalNull` | Join by `input` to the [comparison map](flutter-widget-roles.md). Read omission and null eligibility before testing absence. |
| `omitted`, `omittedAt`, `nulls`, `nullAt`, `expressions` | Count omissions and explicit null literals with one witness each. `expressions` counts outer syntax forms of supplied expressions. The value of a variable or call may still be null. With no call, omissions and supplies are both 0. |
| `testValue`, `exampleValue`, `sdkValue` | The argument start within the selected supplying call in the corresponding `At` column. Named arguments begin at the label. A position can select a different witness from the constructor row. |
