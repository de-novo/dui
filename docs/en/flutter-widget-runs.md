English | [简体中文](../zh-CN/flutter-widget-runs.md) | [한국어](../ko/flutter-widget-runs.md)

# Flutter widget scenarios by constructor

[Original cases](flutter-scenario-index.md) · [Positions and controls](flutter-widget-roles.md) · [Owners](flutter-widget-lookup.md) · [Evidence](flutter-evidence.md)

[dui `8e27b005d`](https://github.com/de-novo/dui/tree/8e27b005d28a239c000e6ca681d19f0e11a5ed3b) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

`WC` and the five digits of a [source ID](flutter-records.md) identify one public call in this supplement. Start at its scenario, follow the matching ID to the constructor and inspect its actual input positions. Different constructors of one class share a question. Run them independently. This register is separate from the original `849` cases.

## Coverage in this supplement

| Group | Types | `WC` | Inputs | `T` | `E` | `U` | Blocks | `testWidgets` | Supplied |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [`cupertino`](flutter-widget-cupertino-runs.md) | 58 | 81 | 904 | 3489 | 323 | 92 | 1426 | 3383 | 636 |
| [`material-a-c`](flutter-widget-material-a-c-runs.md) | 40 | 59 | 794 | 1238 | 526 | 52 | 941 | 1186 | 489 |
| [`material-d-i`](flutter-widget-material-d-i-runs.md) | 51 | 66 | 978 | 1991 | 325 | 117 | 1404 | 1902 | 719 |
| [`material-j-r`](flutter-widget-material-j-r-runs.md) | 46 | 53 | 814 | 8561 | 827 | 96 | 4614 | 8325 | 622 |
| [`material-s`](flutter-widget-material-s-runs.md) | 26 | 34 | 655 | 3144 | 644 | 23 | 2413 | 3018 | 449 |
| [`material-t-z`](flutter-widget-material-t-z-runs.md) | 26 | 28 | 416 | 2036 | 254 | 69 | 1309 | 1951 | 343 |
| `cupertino` · companions | 1 | 1 | 6 | 23 | 4 | 2 | 18 | 23 | 6 |
| `material-j-r` · companions | 2 | 2 | 28 | 117 | 7 | 1 | 44 | 111 | 26 |
| `material-s` · companions | 2 | 2 | 14 | 96 | 8 | 0 | 50 | 96 | 7 |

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
