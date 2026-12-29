English | [简体中文](../zh-CN/flutter-handoff-cases.md) | [한국어](../ko/flutter-handoff-cases.md)

# Flutter cases for a value that crosses an API boundary

[Value paths](flutter-handoffs.md) · [Match rules](flutter-handoff-fields.md) · [Absent links](flutter-handoff-limits.md) · [Further operands](flutter-handoff-operands.md) · [Follow a change](flutter-handoff-cases.md) · [Earlier counts](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

These are source-based expectations. Host, model and frame results remain `unverified`. For each case keep one parent and key unless changing identity is the test. Record the initial input, receiving object, chosen argument, event time, callback arguments and result, next parent input and post-frame semantics and geometry. Keep the [official host record](flutter-host-evidence.md) independent of the [widget cases](flutter-widget-runs.md).

## Switch drag and parent response

Start on the Material path with a non-null handler. For `sdk26086.2`, `hs18703` marks the boolean passed into the internal constructor. [The drag-end check](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L886) compares `hs18721` with the current input in `hs18722`. Use the controller position at that instant. A pointer coordinate alone cannot establish that position.

| `position.value` | `hs18721` | Request if initially `false` | Request if initially `true` |
| --- | --- | --- | --- |
| `0.49999999999999994` | `false` | None | `false` |
| `0.5` | `true` | `true` | None |
| `0.5000000000000001` | `true` | `true` | None |

The three rows come from [`hs18721`](../evidence/flutter/3.50.4/handoffs/numbers.tsv). If a gesture skips a sample, record the measured position. Do not report the numeric control as an observed gesture. For each requested change, let the parent accept, decline or supply the value one frame later. On update compare `hr104752` with `hr104754` in [`cb22971`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L753). The former reads the previous widget. A new identity or a missing parent rebuild can bypass this comparison. Repeat with a null handler and check [`cb22984`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L786) before trying to dispatch.

## Enablement and callback results

| Path | Vary one input | Expected difference to verify |
| --- | --- | --- |
| `sdk11950.2` · [`cb10396`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L242) | `ElevatedButton` with neither callback, press alone, long press alone, both. Run a tap and a long press from clean state. | Either callback can enable the button. Inspect [both bindings](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L556), [enabled semantics](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L594) and [`cb15565`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L892) separately. A long-press-only button has no short-press callback to invoke. |
| `sdk45980.12` · [`cb53624`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L719) | `TreeSliver` with a visible built child. Set `addSemanticIndexes` off, then on. Count [callback invocations](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L720) for one build and index. | Off bypasses the call. On reaches `hr232926` for that path. Distinguish missing invocation from a null return. |
| [`cb53625`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L721) | With indexing on, return `null`, `0` and `2`. Keep `semanticIndexOffset` at `3`. | Look for no added wrapper, then [`IndexedSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L722) with `3` and `5`. Check the final merged semantics tree separately. |

## Keep transformations and scope visible

**`CupertinoActivityIndicator`.** Keep the parent loose. Supply `sdk02357.4` as `0`, `4` and `8`. The [positive radius assertion](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L41) rejects zero when active. For accepted samples, `hv005191` computes [the square dimension](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L122) as `8` and `16`. Observe width and height and the painter radius separately. [`cb30002`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L124) uses the derived width. Repeat with a parent smaller than the square and check final constraints.

**`DropdownButtonFormField`.** Keep [the button cursor and item cursor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1935) different. Follow `sdk11727.36` over `15` steps from `hv036998` through `hv040395`. Open the menu, hover one enabled item, then disable it. Inspect `hr072663` and [`cb15734`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L1381) for the item. Set only the item cursor to null and record the state-resolved fallback. Dismiss and reopen to check the new route's identity. Do not infer a mouse cursor from touch alone.

## One argument and 34 possible handlers

In [`cb37586`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L164) a function-valued switch selects a handler before [the node is passed](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L201). The analyzer associates the argument with a formal on `_noCheckRequired`. Applying that signature unconditionally would miss the role selection. Join [`semantics.tsv`](../evidence/flutter/3.50.4/handoffs/semantics.tsv) by `arm` to [the selector cases](flutter-switches.md). Match `value` to `role` and `site` to the selected `handler` and `name`. The `34` arms point to `23` distinct handlers.

| Role paths | Count | Check |
| --- | --- | --- |
| [`_noCheckRequired`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L213) | 7 | Keep one generally valid node and one violating a [general condition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L616). Both pass the role-specific step. |
| [`_unimplemented`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L210) | 5 | `dragHandle`, `spinButton`, `comboBox`, `tooltip` and `hotKey` return a missing-check error in this path. |
| [`_noLiveRegion`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L483) | 2 | For `alert` and `status` vary the live region flag. A set flag produces a role error. |
| [Individual handlers](flutter-semantics.md) | 20 | Compare a valid node with a role-specific violation. Check the selected handler before attributing any general error. |

The [general check](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L207) follows role success. The [update path](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L4216) invokes the check in an assertion. Without assertions this call cannot prove an OS announcement or assistive action. Preserve those as separate, unobserved outcomes.
