English | [简体中文](../zh-CN/react-native-event-cases.md) | [한국어](../ko/react-native-event-cases.md)

# React Native event and state scenarios

[Field paths](react-native-events.md#join) · [Conditions](react-native-value-cases.md) · [Evidence rules](react-native-ui.md#layers)

For each proposed probe keep the platform, build, instance and mount generation, input order, callback data, parent decision, subsequent host value, semantics, geometry and image. A callback request does not establish a committed change. Missing stages remain `unverified`. All examples below are source expectations at `0.89.1`.

<a id="switch"></a>

## RN17 · Toggle, accept, refuse and reset

1. Start with `value=false`. Toggle once. The [change handler](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L203) calls `onChange` with the event (`NP0377`, `NE091`), then `onValueChange` with the boolean (`NP0378`), then stores the reported native value. These calls do not await the handlers' promises. Record call and completion order separately.
2. Let the parent accept `true` or retain `false`. On disagreement the [layout effect](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L211) requests correction only with a usable ref. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitchManager.kt#L128) detaches its listener around correction. The [iOS handler](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L106) returns if the sender matches the prop or there is no emitter. Check the transient thumb, final track color, announcement and any repeated callback. Remount before the parent response as a separate test.
3. Omit `disabled` and set `accessibilityState.disabled=true`. The [Android branch](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L231) computes `enabled` from the combined value. The [iOS branch](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L264) passes the original `disabled` alongside the combined semantics. Compare semantic and physical activation on each OS. Repeat with explicit `disabled=false`.

<a id="edit"></a>

## RN18 · Edit, select and receive a late response

- Begin with `ABCD`. Supply `start=1` alone. [Normalization](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L266) uses `1` as the end. Compare a selection from `1` to `3` and an edit replacing the selection. [The wrapper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L393) calls `onChange` before `onChangeText`. It checks the ref again before saving the native text and event count. Repeat with unmount in a handler. Track `onSelectionChange` separately.
- Accept the edit, then repeat while retaining the previous string. The [synchronization step](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L201) compares native and supplied values before requesting `setTextAndSelection`. Keep the command count and selection endpoints separate from a later text event.

| Native count `7` | [iOS command](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L649) | Android [text](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L780) and [selection](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L509) count check |
| --- | --- | --- |
| 6 | Return | Reject |
| 7 | Continue | Pass |
| 8 | Return | Pass |

The forward count is a predicate boundary only. Passing does not guarantee a visible update. Check [Android command handling](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactTextInputManager.kt#L173), range validity, focus, active composition, selection and final displayed text. Compare plain text and composed input without inferring a user-visible character count from the indices.

<a id="layout"></a>

## RN19 · Resize a label and enlarge the font

1. In a fixed parent, change width from `200` to `160` and back. Repeat with increased font scale. For `NP0075` read [`nativeEvent.layout`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L73) through `NE253` and `NE251`. Compare parent-relative position and size with the mounted frame. A scroll or transform needs an additional coordinate conversion before comparing a screen capture.
2. Repeat the same frame, then update twice before delivery. The [emitter](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewEventEmitter.cpp#L81) can suppress duplicates and reuse pending work with the latest frame. The [JS dispatch path](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/uimanager/UIManagerBinding.cpp#L124) drops a null payload and can add `target` given an event target and a defined instance handle. Compare the [public example](https://reactnative.dev/docs/layoutevent), declared record and actual payload separately.
3. For `NP0407` compare [line records](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L64) (`NE256` → `NE252` → `NE251`), line count, text, ascent, descent, clipping and final glyphs. Preserve per-line metrics when the outer frame stays unchanged. Missing fonts or a missing native observation leave the comparison open.

<a id="range"></a>

## RN20 · Read a range and invoke an accessibility action

1. Use `NE132` for state and `NE133` for a [range](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewAccessibility.js#L198). Start at minimum `20`, current `40`, maximum `100`. [View](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L99) resolves each corresponding ARIA input ahead of the nested member on a non-nullish value. Try `aria-valuenow=0`, `aria-checked=false` over `mixed` and removal. A zero or false override must survive this step even if a later range check fails.
2. For the original range without text, [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L569) passes `40 / (100 − 20) = 0.5` to a percentage formatter. The relative position `(40 − 20) / (100 − 20) = 0.25` is a separate comparison. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/ReactAccessibilityDelegate.kt#L144) reads integers and requires a positive span with the current value inside inclusive bounds to set range info. Test endpoints, one step outside, a missing endpoint, a zero span, fractions and an explicit text override. Record the native accessibility object and actual speech separately. Treat the zero span as unresolved on iOS.
3. Supply an action name and a localized label (`NE130`). Compare the [emitted name](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewEventEmitter.cpp#L14) with `NE131`. Its optional `value` cannot be required of every sender. Hide the group with [`aria-hidden`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L84), restore it, and check descendant traversal, focus and activation independently of visual opacity.

<a id="window"></a>

## RN21 · Scroll one row into view

Fix viewport height at `400`, item length at `100` and visible length at `50`. With threshold `50`, [item coverage](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L342) reaches `50%` while viewport coverage is `12.5%`. Compare `49`, `50` and `51` visible units. The helper takes the fully visible branch first. Check [floored edges](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L145), zero overlap and missing cell metrics separately.

Compare the [default object](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L92) with a supplied empty object. The [threshold check](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L120) requires exactly one mode. Enable `waitForInteraction` and `minimumViewTime` (`NE005`). Test before and after an interaction, then scroll away before the [timer](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L247) fires. Compare [current and changed keys](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L304) in `NE028` with `NE001`. Keep previous keys leaving the window, duplicate keys and clipped rows separate from actual pixel visibility.

<a id="pointer"></a>

## RN22 · Move two contacts over a scrolled child

Track `NP0248` through `NE259`, `NE258` and `NE257`. The [pointer payload](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/PointerEvent.cpp#L14) uses client coordinates for page coordinates and supplies separate offsets and screen positions. Hold one contact, move the other, scroll the parent and cancel. Record pointer identity, primary flag, pressure, hit target, coordinate origin and cancellation in order.

For `NP0276` keep the responder envelope (`NE248`, `NE241`) apart from `NE260`. The [touch emitter](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/TouchEventEmitter.cpp#L27) also populates `targetTouches`, absent from the [declared record](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L242), and projects one changed contact when available. Compare all contact sets by identifier. Do not assume the first changed contact is the primary pointer, or that a touch guarantees a [completed press](react-native-value-cases.md#press).
