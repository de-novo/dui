English | [简体中文](../zh-CN/react-native-view-cases.md) | [한국어](../ko/react-native-view-cases.md)

# React Native view identity and touch targets

[Component paths](react-native-views.md#cases) · [View](#view) · [Text](#text) · [Touch](#touch) · [Drawer](#drawer)

Use the [same inputs](react-native-views.md#ledger) on iOS and Android. These are proposed checks from `0.89.1` sources. Keep route, direction, data, clock, font and pixel ratio fixed until a step changes one. Restore the original and compare it again. All observations remain `unverified`.

<a id="view"></a>

## RN31 · Count the boxes around a label

Wrap a label in an otherwise empty [`View`](https://reactnative.dev/docs/view) with padding `8`. Record the source node, shadow bounds, actual parent and label origin. Change one input per row. A layout displacement can survive flattening. Keep the measured origin even when a wrapper has no native counterpart.

| Change | Source prediction | Separate observation |
| --- | --- | --- |
| [`collapsable=false`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L44) | The wrapper forms a stacking context. | Compare native identity and the unchanged label position. |
| [`testID`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L65) | A nonempty value contributes to `FormsView`. | Inspect the original before adding an identifier for a test. The probe can change the measured hierarchy. |
| [`id` and `nativeID`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L91) | A defined `id` replaces `nativeID`. A nonempty native identifier contributes to the stacking context. | Repeat with an empty string, then omit the override. Resolve the accessible target each time. |
| [`collapsableChildren=false`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L84) | Changes a child trait on the parent. | Insert one more wrapper and distinguish immediate children from grandchildren. |

Repeat with [`unstable_NativeView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewNativeComponent.js#L19) using only accepted props. Trace the missing public wrapper steps for [accessibility state and text ancestry](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L107). Confirm which native fields the caller supplied directly. Keep the preview path separate.

<a id="text"></a>

## RN32 · A linked word inside a sentence

1. Put a second [`Text`](https://reactnative.dev/docs/text) around a word in a paragraph. [An ancestor](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L269) selects `NativeVirtualText` with an optional press wrapper. The [legacy configuration test](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L88) can fall back to `NativeText`. Capture runs, wrapping, baseline, accessible order and the tapped range before and after adding `onPress`.
2. Toggle `selectable` on the outer text. [Selection](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L304) uses [`RCTSelectableText`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L98) when `enablePreparedTextLayout` is on. The [default](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L228) is `true` here. Compare both flag values if built variants exist. Recheck [`userSelect`](react-native-style-cases.md) and the [pressable path](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L545) separately.
3. Compare a direct [`unstable_NativeText`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L81) with the top-level result. Inspect [supplemental descriptors](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L120) and the inline content. Preserve a single paragraph with attributed ranges when observed. Increase font size until the linked word crosses a line and verify both hit rectangles.


<a id="touch"></a>

## RN33 · Press the same child four ways

Use one `View` child with a label and an opaque background. Give each control the same counting `onPress`. Compare rest, down, release, drag outside and cancel using the [same delay sequence](react-native-value-cases.md#press). Record the target, the layer that changes and the final count.

| Control | Check on press | Check on change |
| --- | --- | --- |
| [`TouchableHighlight`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L163) | Underlay defaults to black for an omitted color. The active child opacity defaults to `0.85`. | Compare the outer background with the [cloned child](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L290). A `Fragment` bypasses this style clone. Check the wrapper's size. |
| [`TouchableOpacity`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableOpacity.js#L137) | Press-in requests `0` ms on responder grant or `150` ms on the other path. Release requests `250` ms. | The [animated wrapper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableOpacity.js#L159) targets `0.2` by default. Set its style opacity to `0.6` and check the return target. Sample observed frames separately from requested duration. |
| [`TouchableNativeFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L312) | A single child is cloned. Android can update the hotspot and pressed state. | Swap [background and foreground](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L374) with `useForeground`. Compare obscured feedback. On iOS this helper returns `null`. Test the handler independently. |
| [`TouchableWithoutFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L228) | The child [receives props](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L278) through cloning. | Insert a child component that drops forwarded responder props. Look for lost presses and accessible names. Try two sibling children at the single-element check. |

<a id="drawer"></a>

## RN34 · Open the navigation panel

Use a content label and a distinct navigation label. On Android [the two wrappers](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L67) put content first, then the panel. The [manager](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/drawer/ReactDrawerLayoutManager.kt#L200) accepts indices `0` and `1` and rejects a third direct child. A drawer width of `100.25` at density `2` gives `200.5` before [rounding](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/drawer/ReactDrawerLayoutManager.kt#L114), hence `201` px for this conversion. Compare the final constrained width separately.

Issue [`openDrawer` and `closeDrawer`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L167) on an attached ref. Compare command time, slide position and [open or close events](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L136). Check when panel `pointerEvents` changes between `none` and `auto`. Drag halfway and cancel with the keyboard visible. Repeat with `keyboardDismissMode` set to `on-drag`. Record focus and keyboard dismissal separately.

On iOS the [fallback](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidFallback.js#L31) passes children through a [plain view](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/UnimplementedViews/UnimplementedView.js#L27). The navigation renderer is absent from this branch. Opening and closing throw. Compare the development border with a release build and with [the progress fallback](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.js#L42). Keep this result distinct from an unavailable observation.
