English | [简体中文](../zh-CN/react-native-fabric-cases.md) | [한국어](../ko/react-native-fabric-cases.md)

# Fabric field checks for visible changes

[UI map](react-native-ui.md) · [Fabric fields](react-native-fabric-props.md) · [Values and resets](react-native-fabric-defaults.md) · [Cases](react-native-fabric-cases.md)

These are proposed variants of the [first screen](react-native-screen-cases.md) at RN `0.89.1`. All are `unverified`. Use fixed local data, the same route, OS, build, dimensions, density, fonts, direction, theme and clock. Change one factor per replay. Compare a fresh mount, an unrelated update with the key absent, an explicit removal and a remount. Capture the wrapper output and admitted native payload before applying any reset rule.

<a id="rn163"></a>

## RN163 · Switch value and color

Start with the [two controls](react-native-switch.md#ownership). Tap only `on-off-initial-off`. Verify that its label changes and the neighbor stays on. In separate controlled variants reject the change, disable the control and recolor it. Compare Android [`enabled`, `on` and `trackTintColor`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L243) with iOS [`disabled`, `value` and `onTintColor`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L266) against their own frames. Follow `FN06` and `FN21`. Inspect the thumb position before and after reconciliation. A callback, a transient movement and the final controlled value need distinct evidence.

<a id="rn164"></a>

## RN164 · Modal over the switch

Omit `visible` on first render. Change it to `false`, interrupt dismissal by reopening and finally close. Compare `FC485` with the wrapper default, window order, dim layer, focused element, touch owner and dismissal callbacks. Try the same switch position while covered and after closing. Record when an underlying action becomes possible. Stop at a missing window or transition event.

<a id="rn165"></a>

## RN165 · Android padding and text history

Use a two-line field with a descender and combining marks. Run [both removal histories](react-native-fabric-defaults.md#padding). Compare `FC012` and `FC176` with the emitted diff and measured baselines. Set `paddingStart=0`, change `paddingLeft` and remove the logical edge. Repeat in RTL, then with larger text. Record per-side theme insets, clipping, selection handles and cursor bounds. Flag a stale start edge even when the text content matches.

<a id="rn166"></a>

## RN166 · Wrap, edit and enlarge

Use the same narrow width for a paragraph and an editable field. Move `numberOfLines` from 1 to 2 and then remove it. Change the system text scale while editing, preserving the selection. Compare line ends, truncation, content height and the next row. For Android, log whether the selected branch saw `minimumFontScale`. On iOS, record `autoCapitalize` in both fields and the resulting input trait. A keyboard suggestion or replacement needs real input evidence.


<a id="rn167"></a>

## RN167 · Competing edges in a scroll row

Place the same row under `FN03` on Android and a vertical scroll container separately. Set `marginStart=4` with `marginInlineStart=12`, then `marginTop=4` with `marginBlockStart=12`. Expect start 12 and top 4 at the alias step when both pairs arrive. Remove the winning input and record the resulting slots. Repeat in RTL and compare physical bounds, clip, visible row and hit point. For `normal` and `fast` hold the initial offset and gesture fixed. A changed stop position alone cannot identify a rate.

<a id="rn168"></a>

## RN168 · Background aliases through a theme change

Use two distinguishable local gradients on a fixed box. Compare each supported spelling alone, then both if the project admits them. Reverse order. Clear the stable key while keeping the experimental one. Follow `FC227` and `FC285`, size, position and repeat through light and dark frames. Preserve the first rejection at the wrapper or style filter. Compare layer order, visible stops, clip and the next press. Never inject a rejected key to complete an app observation.

<a id="rn169"></a>

## RN169 · iOS scale and reuse

Toggle `shouldRasterizeIOS` on a row with sharp text and a rounded outline. Compare `FC342` with `FC341` only if the active path reaches each name. Record the display scale, layer scale, bounds and pixels before reuse, after removal and on a fresh row. Move the row offscreen and back. If the layer changes but pixels agree, keep both observations and leave other scales open.

<a id="rn170"></a>

## RN170 · Role, focus and action

Set conflicting `role` and `accessibilityRole` on a labeled control, then remove the first. Change selection from absent to `false` to `true`, disable the control and restore it. Check `FC098`, `FC100` and `FC110` against the OS tree, focus order, marker and action result. On iOS, trace `onMagicTap` from registration through `FC108` to the callback. If the bridge is missing, keep that action open even if a finger tap works.

## Evidence for each replay

Keep [declaration](react-native-host-inputs.md), [host observation](react-native-host.md), [versioned conversion](react-native-model.md), shared layout, drawing and independent checks separate. Retain the winning value, unit, state and event sequence. Keep a known missing style in `unmodeledStyle`. For other gaps keep the missing state, resource, action or measurement explicit. A drawing limit needs `unrenderable` and a reason.

Compare against an independent same-state native reference per OS. Check both GPUI entries at 390 × 844 and 1440 × 920. If a host cannot start, stalls or times out, keep the last confirmed stage and a labeled static fallback. Record the missing native observation. Keep the default path free of simulators and emulators.
