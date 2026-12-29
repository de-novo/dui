English | [简体中文](../zh-CN/flutter-search-scenarios.md) | [한국어](../ko/flutter-search-scenarios.md)

# Flutter project case · Search replay scenarios

[Start at the app entry and follow the next action](flutter-screen-replay.md) · [Saves and recovery](flutter-replay-saves.md)

[State](flutter-search.md) · [Test differences](flutter-search-tests.md) · [Expected dimensions](flutter-search-layout.md) · [Model and rendering](flutter-search-model.md)

These are proposed experiments for [#2038](https://github.com/de-novo/dui/issues/2038). All lack an end-to-end run. Start with `PS01–PS05`, `PS13`, `PS15`, `PS18`, `PS21` and `PS24`. Keep the [official host decision](flutter-host.md) separate from observing a widget in a trusted experiment. No server, simulator or emulator belongs on the default path.

## Shared starting conditions

Use the [local-data route](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/integration_test/app_local_data_test.dart#L55) with a signed-in session and an empty itinerary. Record the [host inputs](flutter-host-scenarios.md) including the entry, SDK, resolved packages, device profile, error log, clock, event order and frame ID. For a first comparison propose 390 × 844 logical pixels, DPR 1, zero insets, Android target, English, LTR, fixed fonts, light theme, identity text scaling and traditional focus. Keep a single civil day away from a month boundary. Freeze both app time and scheduler time independently. If that is impossible, report the specific uncontrolled input.

Run `PS01–PS05` in order. Branch from `PS04` before submitting unless a case states otherwise. Recreate the branch by replaying inputs, check the precondition and change only the designated factor. Keep callbacks, writes and [frames](flutter-observations.md) as distinct events. A missing asset, network request or plugin result needs its own explicit status.

## First comparison and reversals

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| PS01 | Open search and let the local load finish. | Capture construction, first and settled frames. Verify the empty form, button identity, disabled state and no submit tap action. Record exposed nodes separately. <a id="case-ps01"></a> |
| PS02 | Tap the disabled button, then select the visible continent used by the sample. | Zero saves or navigation from the tap. Record selected name and sibling tint after selection. The form is still invalid. <a id="case-ps02"></a> |
| PS03 | Choose the next two dates and confirm. | Verify both dates, formatted text and closed picker. With zero guests compare the disabled reference immediately before the next event. <a id="case-ps03"></a> |
| PS04 | Add one guest. | Compare with `PS03`. Require count 1, same submit lifetime, enabled state, action eligibility and new colors. At the proposed baseline check `(20, 768, 350, 52)`. <a id="case-ps04"></a> |
| PS05 | Press the center, hold briefly and release inside. | Separate press, ink, release, write, result clear, route request, redirect and first frame of results. Check the saved fields and one write. <a id="case-ps05"></a> |
| PS06 | Remove the last guest. Repeat at zero. | Return to disabled. The second tap may notify while the visible count stays zero. Count notifications and frames separately. <a id="case-ps06"></a> |
| PS07 | Tap the same continent again. | Selection clears. Preserve dates and guests. Check the opacity transition and disabled action. <a id="case-ps07"></a> |
| PS08 | Open dates then cancel. | The previous range clears when the picker returns null. Check button, hint and [focus return](flutter-focus.md). <a id="case-ps08"></a> |

## Result timing and changes in ownership

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| PS09 | Delay the first save and tap again while running. | Check the visible button and the command guard independently. Expect one write during overlap. A later tap after completion is a different case. <a id="case-ps09"></a> |
| PS10 | Return an error from a controlled repository, then retry once. | Record the test substitution, cleared result, feedback and current input on retry. Only successful completion requests results. <a id="case-ps10"></a> |
| PS11 | After that error clear the range before retry. Separately throw during save. | Compare invalid-submit rejection with a failed future. Inspect debug and release modes independently. Do not synthesize a successful save or an error action. <a id="case-ps11"></a> |
| PS12 | Replace the view model, then finish an older pending save. Repeat after leaving the screen. | Require listener ownership and an occurrence ID. No stale navigation or feedback from the detached listener. Retain the actual repository write. <a id="case-ps12"></a> |

## Environment and access

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| PS13 | Change system brightness, then restore it. Repeat from `PS03`. | Compare both endpoints with the [color table](flutter-search-layout.md). Sample a transition frame separately. Preserve user data, action and button occurrence. <a id="case-ps13"></a> |
| PS14 | Recreate the app cold in dark mode. | Replay the same inputs and compare with the settled dark update. Separate theme cache, font changes and route resets. <a id="case-ps14"></a> |
| PS15 | Change the scaler and restore it. | Use 18, 28, 36 and 42 as outputs for the declared 18. Compare resolved padding, available width, actual line boxes and clipped ink. Reject double scaling. <a id="case-ps15"></a> |
| PS16 | Test either side of both width thresholds, then reduce body height. | Use the [dimension rows](flutter-search-layout.md). Include nonzero top inset and a 1 pixel overflow. Compare the whole column, hit targets and warning area. <a id="case-ps16"></a> |
| PS17 | Change DPR only. Separately change navigation mode. | Keep logical size fixed. Check snapped outlines. Compare [traditional and directional focus](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/ink_well.dart#L1327) on the disabled button. Record actual focus and enabled separately. <a id="case-ps17"></a> |
| PS18 | Dispatch a tap through the current semantic node. Repeat from `PS03`. | Check [button flags](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L597) and [action binding](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/ink_well.dart#L1395). Reacquire node IDs after each frame. Compare label, bounds, action count and resulting write to the pointer case. Leave OS speech for device verification. <a id="case-ps18"></a> |

## Failure controls

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| PS19 | Complete loading after the user edits dates. Supply a stored start without an end. | Compare with a fresh instance. An existing range can survive. Check late continent and guest changes and source ownership. <a id="case-ps19"></a> |
| PS20 | Store a negative count, then change it through the setter. | Compare direct load with setter clamping. Verify displayed count, validity and notification even when both states are disabled. <a id="case-ps20"></a> |
| PS21 | Repeat an active press under the other mobile target. | Apply the [splash rejection](flutter-search-model.md). If only an overlay survives, retain the unavailable dynamic effect, source and frame. Reject a full match based on the resting image. <a id="case-ps21"></a> |
| PS22 | Remove the child height fact only. Separately withhold its unit. | Distinguish missing evidence, a changed app input and unresolved conversion. The generic button fixture cannot supply the missing geometry. <a id="case-ps22"></a> |
| PS23 | Select the two mismatched [server keys](flutter-search-tests.md) as offline lookup controls. | Fail the target join if there is no unique matching key. Retain the attempted spelling. Never retry by silently changing separators or starting a server. <a id="case-ps23"></a> |
| PS24 | Change the package lock, font hash or state sequence on one side. | Reject stale evidence before scoring. Repeat with unchanged inputs and a clean process. A consistent failure is a reproducible gap. <a id="case-ps24"></a> |

## Independent comparison

| Step | Required evidence |
| --- | --- |
| A | From the official host retain an independent reference of the original tree, final geometry, text runs, semantics, ordered callbacks and pixels at each checkpoint. Keep it outside conversion. Reject clock drift, frame mismatch or missing resources. |
| B | With the same input manifest collect the shipped CLI artifact, versioned model, unresolved reasons, shared layout boxes, text positions and GPUI output. Use only authorized input facts. Reject reference rectangles copied as layout answers or a new layout in GPUI. |
| C | Match occurrence, part, order and frame before comparing values. Compare state and action exactly. Report signed edge, baseline and hit differences in logical pixels and pixel deltas at native scale. Keep missing observations `unverified` and undrawable cells `unrenderable` with reasons. A partial or missing comparison cannot pass [qualification](https://github.com/de-novo/dui/issues/2048). |
