English | [简体中文](../zh-CN/flutter-replay-saves.md) | [한국어](../ko/flutter-replay-saves.md)

# Flutter · Compass · theme, text size and source saves

[First replay](flutter-screen-replay.md) · [Order](flutter-replay-order.md) · [Actions](flutter-replay-actions.md) · [Data](flutter-replay-results.md) · [Geometry](flutter-replay-geometry.md) · [Verification](flutter-replay-evidence.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

All variants below are proposals. The only sample on disk examined here has column gap 8. No save, restart, update or frame was executed. Separate three causes of change. [Form submission](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L135) replaces app data. System settings change an input to the existing app. A source save creates a candidate code revision. Never infer one from another.

## Keep the action chain intact

| ID | Change | Expected control |
| --- | --- | --- |
| <a id="re01"></a> [`RE01`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main.dart#L36) | `FR10` and `FR11` separately. Light → dark → light at identity scale. | Check [light](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L43) and [dark](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L56), inherited overrides, [actual state colors](flutter-search-layout.md), disabled contrast and focused overlay. Hold guest count and action eligibility. Capture first change, transition and settled frames separately. |
| <a id="re02"></a> [`RE02`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L27) | `FR11` · hold light, change scaler outputs at 18 through 18 → 28 → 36 → 42 → 18. | For the [reference calculation](flutter-search-layout.md) compare per-side padding `144/7`, 12, `60/7`, 6 and `144/7`. Record the full scaler and probes at 14 and 18. Check glyph fit inside 52, baseline, wrap, hit bounds, focus, semantics and the next valid action. |
| <a id="re03"></a> [`RE03`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L42) | `FR16` · scroll until a whole tag group is visible, then change only brightness. Repeat at fixed brightness with large text. | Inspect the [theme extension](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/tag_chip.dart#L39), chip fills, wraps and text over independent image outcomes. Preserve destination identity and record scroll changes. Repeat `FR17` on the same logical card. |
| <a id="re04"></a> [`RE04`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/custom_checkbox.dart#L31) | `FR19` · keep one selected row and enlarge text in the dark theme. Change DPR from 1 to 2 separately at a constant logical viewport. | Compare check paint, [count and confirmation](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_screen.dart#L164), visible actions and line truncation. Do not scale logical coordinates twice. Restore settings and compare against a fresh replay of the same path. |

## Save, supersede and recover

Start again at [`FR16`](flutter-replay-order.md#fr16), Europe, offset 0. Isolate [cross-axis spacing](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L153). Preserve all other inputs and the same [geometry rules](flutter-replay-geometry.md). Give every request a new generation even if its bytes match an earlier one.

| ID | Input | Required evidence |
| --- | --- | --- |
| <a id="r0"></a> `R0` | Open the pinned source. | Require a successful first model, selected path and frames from both viewers. Capture reference screen and next action separately. |
| <a id="r1"></a> `R1` | Save gap 12 and delay its completion. | Capture acceptance and pending status. Run separately without the delay once to establish the control. |
| <a id="r2"></a> `R2` | Save gap 16, finish it, then release the older work. | Require the newer result at model commit, viewer selection and visible frame. Inject a stale model and a stale paint completion separately. Neither may replace the newer one. Recheck card interaction. |
| <a id="r3"></a> `R3` | Introduce an invalid expression at the same site in a future disposable fixture. | Require the diagnostic and a visible failed revision. A retained `R2` must show its own revision and stale status. If no earlier frame exists, show the unresolved state. Do not attribute a new action to the failed revision. |
| <a id="r4"></a> `R4` | Restore gap 8. Repeat with a fresh process and empty application store. | Clear the old failure only after accepting recovery. Compare with `R0` after replaying the same inputs. Retain path, viewport, font, asset and clock provenance. Report any intentional reset. |

| ID | Gap | Second x | Width | Height | Max offset |
| --- | --- | --- | --- | --- | --- |
| L01 | 8 | 199 | 171 | 208.582418 | 3591.648352 |
| L01 | 12 | 201 | 169 | 206.142857 | 3542.857143 |
| L01 | 16 | 203 | 167 | 203.703297 | 3494.065934 |
| L02 | 8 | 724 | 696 | 848.967033 | 16323.340659 |
| L02 | 12 | 726 | 694 | 846.527473 | 16274.549451 |
| L02 | 16 | 728 | 692 | 844.087912 | 16225.758242 |

[`grid`](../evidence/flutter/3.50.4/replay/grid.tsv)

For a [supported development runner](https://docs.flutter.dev/tools/hot-reload), distinguish [reload](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L176), [reassembly](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L1323), [restart](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L191) and a cold launch. Reload normally retains state and rebuilds without rerunning `main` or `initState`. Existing static initializers can survive. Test a changed [theme initializer](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L43) separately from a literal in a build method. A rejected reload, a required restart, retained state and a new process each require their own outcome. No automatic reload contract for the [widget test host](flutter-host.md) is assumed.

Repeat with one missing asset, changed font, changed viewport and an old event delivered to a disposed listener, one at a time. A new code generation, an app command completion and a viewer paint completion run on distinct schedules. Correlate identities explicitly. An archive update establishes only publication. Use [independent checks](flutter-replay-evidence.md) for the visible frame.
