English | [简体中文](../zh-CN/react-native-window-cases.md) | [한국어](../ko/react-native-window-cases.md)

# React Native window, keyboard and scroll scenarios

[Component paths](react-native-views.md#cases) · [Keyboard](#keyboard) · [Insets](#inset) · [Status bar](#bar) · [Scroll](#scroll)

Keep window, viewport, parent and screen coordinates distinct. The arithmetic below uses synthetic inputs in one aligned space to isolate the rule. Record the actual transform, units, keyboard mode, orientation and window identity before applying it. Physical outcomes and viewer parity are `unverified`.

<a id="keyboard"></a>

## RN35 · Keep the last field visible

Focus the last field in a [`KeyboardAvoidingView`](https://reactnative.dev/docs/keyboardavoidingview). Start at `y=80`, height `520`, bottom adjustment `0`. With `screenY=470` and `keyboardVerticalOffset=20` the [effective keyboard edge](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L107) is `450`. Overlap is `150`. Hold everything else fixed while changing [`behavior`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L244).

| Branch | Predicted style change | Independent check |
| --- | --- | --- |
| `height` | Initial height minus overlap gives `370` with `flex=0`. | With a new frame height of `370` the old bottom participates. `150 + 80 + 370 − 450 = 150`. Watch for drift. |
| `position` | An inner view gets `bottom=150`. | Compare the outer frame, the inner origin and `contentContainerStyle`. |
| `padding` | The container receives `paddingBottom=150`. | Check the final child, scroll range and prior padding after hide. |
| Omitted | Default view branch keeps the supplied style. | Compare system window resizing independently. |

Test the exact edge and move it one unit each way. Missing frame data and the [iOS cross-fade condition](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L92) with `screenY=0` produce zero adjustment. Toggle `enabled` while already open. Record the stored bottom as well as the effective value. Hide and refocus. Compare [will events on iOS and did events on Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L207), selection and the first stable frame.

<a id="inset"></a>

## RN36 · Attach the accessory and rotate

- With no children [`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L55) returns `null` on iOS. Add a button, set `nativeID` and use the same `inputAccessoryViewID` on one field. Compare a missing and duplicate match. [Window attachment](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/InputAccessory/RCTInputAccessoryComponentView.mm#L66) searches for a matching input. Without an ID it searches the accessory content and requests first responder. Recheck after detachment. Android warns and returns `null`.
- Rotate with the field focused. Inspect the absolute container and the inner [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L61) with window width. The [iOS update](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/SafeAreaView/RCTSafeAreaViewComponentView.mm#L44) suppresses a change when every absolute edge delta is below `1 / scale + 0.01`. At scale `2` compare one edge changing by `0.50` and `0.52` with all others fixed. Track the updated [padding](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/safeareaview/SafeAreaViewComponentDescriptor.h#L25) through layout. Repeat using standalone `SafeAreaView` on Android and check the [plain branch](react-native-views.md).


<a id="bar"></a>

## RN37 · Two screens share one status bar

[`StatusBar`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L469) returns `null`. Track a window effect with its owner, lifetime, precedence and environment. Do not insert an empty layout box for the component.

| Step | Predicted request after the [stack merge](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L147) | Check independently |
| --- | --- | --- |
| A mounts in light mode with `barStyle=auto`. | `dark-content` with default `hidden=false`. | Record contrast and inset separately. |
| B mounts with only `hidden=true`. | A supplies the style. B hides the bar. | Check native window selection and visibility. |
| Switch to dark mode. | [Appearance changes](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L383) can select `light-content` while hidden. | Compare merged intent and native calls before inferring any pixels. |
| Replace B's style, pop B, then pop A in separate turns. | A's automatic value returns. Finally compare [defaults](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L249) with any earlier imperative changes. | Repeat within one turn to check [coalescing](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L426). |

On iOS inspect the [controller-based setting and SDK guard](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTStatusBarManager.mm#L95) with the [style call](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTStatusBarManager.mm#L235). On Android compare activity, extra windows and [ignored requests](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/statusbar/StatusBarModule.kt#L84). Record the OS version, window ownership, modal state and system constraints.

<a id="scroll"></a>

## RN38 · Refresh, move and zoom

1. Put tall content into a bounded [`ScrollView`](https://reactnative.dev/docs/scrollview). Compare [vertical](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/scrollview/VScrollViewNativeComponents.js#L20) and [horizontal](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/scrollview/HScrollViewNativeComponents.js#L22) content hosts, insets, clipping and offsets before attaching a refresh control. On Android compare the [default row style](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L2022) with an explicit column override and confirm the [mount selection](react-native-views.md#names).
2. Pull vertically with `refreshing=false`. iOS [places the control inside](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1973). Android [clones an outer control](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1989), splits styles and defaults the nested scroll option to `true` here. Accept, delay and reject the update. Compare [`setNativeRefreshing`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/RefreshControl/RefreshControl.js#L125), spinner, scroll position and settled content after each parent response.
3. Request [`scrollTo`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1046) with only `y=120`. The JS command supplies `x=0` and animation enabled. Repeat with `animated=false` and a short content area. A detached ref can stop dispatch. Retain requested position and the actual clipped offset.
4. On iOS pass a fresh mutable rectangle with `animated=false` to [`scrollResponderZoomTo`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1152). It saves and removes the field. The [dispatch](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1166) tests the separate argument. If that argument is omitted the boolean sent is `true`. Compare the deprecated argument set to `false`, the command payload and the measured zoom timeline. The Android guard rejects this path.
