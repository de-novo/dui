English | [简体中文](../zh-CN/react-native-screen-cases.md) | [한국어](../ko/react-native-screen-cases.md)

# React Native first screen verification plan

[UI map](react-native-ui.md) · [Project and CLI](react-native-screen.md) · [Switch path](react-native-switch.md) · [Screen scenarios](react-native-screen-cases.md)

Run each proposed case separately on iOS and Android. Start at [the pinned app entry](react-native-screen.md#entries). Use `rntester://example/SwitchExample/basic` unless a different suffix is named. A and B are the [first and second controls](react-native-switch.md#ownership). All cases remain `unverified`. The official flow supplies actions and requested captures only.

<a id="series"></a>

## RN104 · Establish one instance

Start from a known app data snapshot with recorded locale, direction, light appearance, default text size and fixed viewport. [The helper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/helpers/open-example.yml#L3) stops and relaunches, sends the link twice and may confirm opening on iOS. Log both deliveries, navigation changes and mount IDs. Stop if the targeted instance cannot be distinguished from the list, a stale route or a second mount. Record an independent single-link trial.

<a id="rn105"></a>

## RN105 · Follow all four combinations

| Step | A, B | Independent checks |
| --- | --- | --- |
| [Cold start](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L17) | `Off, On` | A requests `purple`. Record B's default, both thumb bounds and two separate labels. |
| [Tap A](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L21) | `On, On` | Add a capture before tapping B. A requests `yellow`, B must retain its value and identity. |
| [Tap B](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L23) | `On, Off` | Check [both indicators and endpoint](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L25). Match the native pair and accessible states as well. |
| Extra tap A | `Off, Off` | No change to B. Check both targets still act independently. |
| Extra tap B | `Off, On` | Compare to cold geometry. Preserve focus and history separately. |

The [flow](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L7) specifies `15000` ms visibility waits and `5000` ms animation waits. Log elapsed time, native change, JS commit, frame and settlement independently. A timeout, ambiguous selector or detached host invalidates the pairing. The added checkpoints require separate observations.

<a id="rn106"></a>

## RN106 · Reject a change

Select [`controlled`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L308). `controlled-switch` has no owner update. Tap once. Capture any transient native change, the [correction command](react-native-switch.md#control) if sent and the final false value. Keep a second quick tap separate from a tap after settling. A still image alone misses a stuck thumb, a duplicate change or a delayed rollback.

<a id="rn107"></a>

## RN107 · Disabled controls

In [`disabled`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L98), check [initial labels](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L37), then attempt touch and accessibility activation separately on each row. Expect `Off, On` to persist without an accepted owner update. Record actual focus traversal, enabled state, announcements and tints. The upstream crop precedes these attempts.

<a id="rn108"></a>

## RN108 · Shared state across siblings

In [`events`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L163), tap `event-switch-top` and verify both controls of that pair and their common label change. The [other pair](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L192) starts true and stays true. Then change its lower control. Separate mirrored updates from duplicate user events. Reusing the basic screen's independent-row assumption would lose this relation.

<a id="rn109"></a>

## RN109 · Track, thumb and surrounding pixels

[`custom-colors`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L138) requests `#0000ff` for the thumb, `#ff0000` off and `#00ff00` on. Compare both [checked assertions](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L83) with per-part masks, transition end, disabled contrast in a separate case, color space and background exposure. Keep an iOS outline or Android ripple separate from a solid fill.

Also compare [`transparent-thumb-color`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L270) with `transparent` and `#FF000000` over the same track. Retain the original tokens, alpha, compositing and exposed pixels. In the full module, find the unnamed [alert](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L242), [blue container and white thumb](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L260), and the [iOS-only addition](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L341) with [`#ffa500` behind a disabled control](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L216). Check focus transfer and return around the alert. Identify each unnamed row by source and instance. Never synthesize a route suffix.


<a id="rn110"></a>

## RN110 · Change appearance while mounted

At `On, Off` switch light → dark → light. Record [scheme selection](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L270), [text fallback](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterText.js#L34), [light label](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L60) `#000000ff` and [dark label](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L101) `#ffffffff`. Check [grouped background](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L318) from [`#f2f2f7ff`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L71) to [`#000000ff`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L112) only where visible. Preserve explicit A colors, measure B's defaults and check whether the host recreated the controls. Compare a separate cold dark launch with its own initial values.

<a id="rn111"></a>

## RN111 · Increase text size

Hold `On, Off`, width and theme constant. Compare iOS default and a named larger content size category with Android font scale `1.0` and `1.3` where supported. Record the effective settings per OS without equating them. Measure font identity, resolved size, baseline, label bounds, line count, row height, overlap, focus ring and hit region. Return to default, then repeat with RTL. A relaunch starts a separate series.

<a id="rn112"></a>

## RN112 · Window threshold and chrome

Compare effective [window heights](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L111) `599`, `600` and `601` with and without [deep link history](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L302). Only the first with that history requests hidden chrome. Verify [iOS native tabs and reported insets](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L338), [Android status and navigation elements](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L374), back action, content origin and the crop relative to the full window. Keep device pixels separate from logical height.

<a id="rn113"></a>

## RN113 · Missing service and stale result

On a future [bounded host](react-native-host.md#limits), request a surface without iOS tab support or Android switch measurement. Record the first missing registration or service. Preserve the labelled source fallback, use `unrenderable` with a reason only for a confirmed drawing failure, leave unknown geometry absent and keep unobserved results `unverified`. Change selection before the old reply, then repeat with a timeout. Never replace the new selection or start an emulator to fill it.

<a id="rn114"></a>

## RN114 · Acceptance and regression

1. Keep full original frames and crops, event times, native hierarchy and accessibility evidence from each independent platform run. Record package, OS, build, route, action sequence, instance, assets and settings. A test selector or a stored image alone is insufficient.
2. Follow each measured fact through a versioned model field or documented gap, shared layout and both GPUI viewers at `390 × 844` and `1440 × 920`. Record per-node coordinates, text, control parts, missing resources and differences on the same input. Predeclare tolerances per measurement. Reject wrong values, stale frames, lost labels, clipped controls or invented assets even when the aggregate pixel score passes.
3. Repeat with identical inputs and preserve a separate diff for each OS. Recheck established Web and Flutter cases after any later shared change. Keep [#2241](https://github.com/de-novo/dui/issues/2241) open until actual evidence exists. [Demonstrations](https://github.com/de-novo/dui/issues/2247) follow visual support and carry no release approval.
