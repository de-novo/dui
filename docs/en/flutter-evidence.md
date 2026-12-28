English | [简体中文](../zh-CN/flutter-evidence.md) | [한국어](../ko/flutter-evidence.md)

# Flutter comparison record

[Full journey](flutter-screen-replay.md) · [Module comparisons](flutter-replay-evidence.md) · [Source data](flutter-replay-results.md)

[Assessment](flutter-audit.md) · [Priorities](flutter-next.md) · [Case IDs](flutter-scenario-index.md) · [Official project](flutter-search.md)

**First question** · Can the shipped CLI produce a disabled button, enable it after one guest is added, handle a single submission and preserve the input across a theme or text change? Use the same button instance until the app replaces it. Compare each fact at its own stage. The example below is a proposed acceptance record for [#2038](https://github.com/de-novo/dui/issues/2038). No schema or behavior changes here.

<a id="three-checks"></a>

## One action across three modules

At [dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3), select [`FR10–17`](flutter-replay-order.md#fr10) and the [save sequence](flutter-replay-saves.md#r0). These are controls for a future host. Preserve the input revision, attempt, active route, occurrence, environment and ordered event IDs. Follow [all module checks](flutter-replay-evidence.md) for conversion, layout, rendering and independent verification.

| Module | Keep | Negative control |
| --- | --- | --- |
| Execution runtime | Actual hit, callback acceptance, write and route outcome with separate event and frame times. | Delay the write, then deliver it to a replaced owner. Reject attributing its result to the active form without an observed effect. |
| State machine | Ordered attempts, accepted changes, unchanged visits, gaps, available actions and selected history. | Compare an ignored submit with a handled decrement at 0. Identical final pixels can hide a distinct future path. |
| Viewer | Selected path, model revision, visible frame and next hit target in each viewer at both sizes. | Release `R1` after `R2`, fail `R3`, restore `R4`. Verify latest paint, explicit stale state, recovery and a second interaction in the restored frame. |

## Freeze one comparison

Use the [Compass search screen](flutter-search.md), [source tests](flutter-search-tests.md) and [geometry derivation](flutter-search-layout.md). Record each side's actual revision and hashes. A mismatched package lock, font or input sequence invalidates this comparison. Recompute the prediction when a premise changes.

| Record | Proposed first comparison |
| --- | --- |
| Sources | [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml), Flutter `3.50.4`, engine and Dart pins from [the build record](flutter-builds.md). Calculations assume `material_ui 1.5.0`. A resolved application lock has not been confirmed. Record the actual import and package configuration. |
| State | Use the local data path, a synthetic signed-in state and an empty itinerary. Fix the civil day away from a month boundary, time zone, app clock, binding clock, seed and responses. Do not publish session data. |
| Environment | Android target first, then iOS independently. Set the body and view to `390 × 844` logical pixels, DPR `1` and zero insets. Start in English, LTR, light theme, identity text scaling, fixed fonts and traditional focus. Record the actual host OS independently of [platform selectors](flutter-mobile-scope.md). |
| Identity | Record project, build and model revision, screen, declaration and source span, mounted occurrence, parent, slot, key or index, part, state revision, event index, frame time and view. Bind each result to a specific run. Duplicate or absent matches stay unresolved. |

## Expected transitions

Complete the first four rows in sequence. For later branches replay through `PS04` before submitting, unless a row names a different starting state. Capture the first, changed, intermediate and settled frames with independent event logs. The [full scenario](flutter-search-scenarios.md) supplies reversals, save races, failures and cold restarts.

| ID | Change | Expected original and check |
| --- | --- | --- |
| [PS01](flutter-search-scenarios.md#case-ps01) | Load local data. | Empty form and disabled submit. Check absence of a submit tap action separately from the node's visible label. |
| [PS02](flutter-search-scenarios.md#case-ps02) | Tap, then select a continent. | No save or navigation on the disabled tap. Selection changes and submit stays disabled. |
| [PS03](flutter-search-scenarios.md#case-ps03) | Choose and confirm the next two dates. | Picker closes. Verify the formatted range. Keep this disabled frame with zero guests as a paired control. |
| [PS04](flutter-search-scenarios.md#case-ps04) | Add one guest. | Same button, newly enabled. Verify the visual and hit boxes separately. Check action availability and colors below. |
| [PS05](flutter-search-scenarios.md#case-ps05) · [PS09](flutter-search-scenarios.md#case-ps09) | Press and release inside. Separately delay completion and repeat during save. | Check press, feedback, release, one write during overlap, result, route request and destination. No navigation proof until the destination is observed. |

## Environment, alternate actions and failures

| ID | Change | Expected original and check |
| --- | --- | --- |
| [PS13](flutter-search-scenarios.md#case-ps13) · [PS14](flutter-search-scenarios.md#case-ps14) | Switch light to dark and back. Repeat from `PS03` and compare a cold dark start. | Compare resolved colors and transition frames. Preserve guest count, dates, action and instance during an in-place update. |
| [PS15](flutter-search-scenarios.md#case-ps15) · [G21](flutter-text.md#case-g21) | Change the text scaler and restore it. | Check actual size at each input, resolved padding, baseline, clip, hit region and semantic bounds. Reject double application. |
| [PS18](flutter-search-scenarios.md#case-ps18) · [A12](flutter-input.md#case-a12) | Activate through semantics, then repeat from `PS03`. Compare a keyboard activation where available. | Acquire the current node each time. Compare exposed actions, delivery, callback and resulting write. A direct callback call bypasses this check. |
| [PS21](flutter-search-scenarios.md#case-ps21) · [PS22](flutter-search-scenarios.md#case-ps22) | Change target during a fresh replay. Separately withhold the height or its unit. | Check the selected splash. A static overlay can match at rest while the moving effect is missing. Missing input and missing unit need independent reasons. |
| [PS24](flutter-search-scenarios.md#case-ps24) · [O20](flutter-host-scenarios.md#case-o20) | Change one dependency on one side. Finish an older job after a newer edit. | Reject stale results before scoring or replacement. Compare a clean rebuild, reload and eligible retained state. |

## Predictions to challenge

The [source calculation](flutter-search-layout.md) uses the submit child height and the form's own spacing. The frame is relative to the body, in logical pixels. The colors are resolved values in `RRGGBBAA` before compositing. The values below are independent checks to perform. Never feed predicted rectangles or reference pixels into the renderer.

| Input | Predicted result | Host | dui |
| --- | --- | --- | --- |
| `390 × 844` · `PS04` | `(x, y, width, height) = (20, 768, 350, 52)` | `unverified` | `unverified` |
| `600 → 601 → 839 → 840` · `PS16` | `width = 560 → 401 → 639 → 800` | `unverified` | `unverified` |
| `PS03` · light / dark | `1010101f + 10101061` / `ffffff1f + ffffff61` | `unverified` | `unverified` |
| `PS04` · light / dark | `101010ff + fff7faff` / `fff7faff + 101010ff` | `unverified` | `unverified` |
| `PS05` · pressed overlay | `fff7fa1a` / `1010101a` | `unverified` | `unverified` |
| `PS15` · `scale(18) = 18 → 28 → 36 → 42` | Side padding `144/7 → 12 → 60/7 → 6` | `unverified` | `unverified` |

Each color pair gives background then foreground. The pressed row covers the overlay only. Record the effective shape, clipping, ink animation, focus highlight, density and text independently. A width of `600` or `840` takes the outer spacing branch. Both neighboring widths test strict inequalities.

## Record the first disagreement

| Stage | Evidence to retain | Reject the comparison when |
| --- | --- | --- |
| Declaration | Source, selected constructor, named or positional argument, presence, default and override chain. | Only a spelling, package guess or route name is available. |
| Observation | Mounted element, effective value, frame, part, events, render and semantic trees, observed hit and bounds. | The sample spans frames or a substitute is presented as an original platform result. |
| Conversion | Versioned model, selector, source order, unit conversion, accepted state, written property or gap with origin. | A missing unit becomes a default, or a callback takes a fabricated result. |
| Layout | Shared `dui-layout` constraints, bounds, line breaks, baselines, clips and transforms. | Expected rectangles are copied into the result or another renderer repeats layout. |
| Rendering | GPUI output at model positions, paint order, visible text, overlays, unsupported features and affected region. | A similar color hides a missing splash, clip, layer or wrong text metrics. |
| Verification | Independent original, CLI result, same case and revision, comparison policy, measured deltas, logs, artifact digests and repeat results. | The expected result comes from the converter being tested, or the comparison omits a required channel. |

Require exact occurrence, discrete state, action order and write counts. Before collecting results, agree on geometric and pixel tolerances, image format, color space, text metrics and timing windows. Record signed edge and baseline errors, changed pixel count and bounds, maximum channel delta and a separate hit and semantics verdict. Keep any unexplained divergence open. No numeric acceptance threshold is assumed.

If any required original is absent, keep the comparison `unverified`. If the cell cannot be drawn, also mark it `unrenderable` with the reason. A visible placeholder or supported subset never clears either verdict. See the [model rejection example](flutter-search-model.md) and [host boundary](flutter-host.md).
