English | [简体中文](../zh-CN/react-native-app-views.md) | [한국어](../ko/react-native-app-views.md)

# React Native app views and tab geometry

[UI map](react-native-ui.md) · [App views and tabs](react-native-app-views.md) · [Controls and commands](react-native-app-controls.md) · [Children and nested roots](react-native-app-roots.md)

A [switch screen](react-native-screen.md) can have the correct switch and the wrong tap location. Trace the window, app shell and content as separate boxes. The source here is [RNTester](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L39) at `83347d9dad0e9049beaa0ed77826832534af0bc2`, alongside [dui at the analysis baseline](https://github.com/de-novo/dui/tree/51982299e8c7c24a7c6e312c977dda1eee606258/docs). All cases below are proposals. Mounts, events, screenshots and accessibility output remain `unverified`.

<a id="app-inventory"></a>

## Which hosts belong to the app

[Host inventory](../evidence/react-native/0.89.1/app/hosts.tsv) covers direct calls to `codegenNativeComponent`, `requireNativeComponent` and `NativeComponentRegistry.get` across `288` JS and `4` Flow companion files in the app. Counts are `3`, `4` and `0` respectively. The `7` names stay separate from the [`32` public components](react-native-entry.md) and [companion packages](react-native-companions.md). It lists explicit fields, excluding spreads. A dash means no matching path here. Dynamic aliases and linked third-party libraries need separate evidence.

| Screen | iOS | Android |
| --- | --- | --- |
| [Navigation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L335) | [`RNTesterTabsIOS`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTabsIOSNativeComponent.js#L52), Android excluded | [`Pressable` with text and images](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterNavbar.js#L33) |
| Layout marker | [`View`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/ReportFullyDrawnView/ReportFullyDrawnView.js#L15) | [`RNTReportFullyDrawnView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/ReportFullyDrawnView/ReportFullyDrawnView.android.js#L11) |
| [`NewArchitectureExample`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/NewArchitecture/NewArchitectureExample.js#L28) | [Fabric and legacy](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L151) | [Both managers](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L153) |
| [`FabricInteropLayer`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L156), [`RCTRootViewIOSExample`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L295) | `1` custom container, `2` embedded apps | No corresponding catalog registrations |

Compare [Fabric names](https://reactnative.dev/docs/fabric-native-components-introduction) against [`AppSpecs`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L41), [iOS pods](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/Podfile#L56), the [conditional component map](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/SceneDelegate.mm#L115) and [Android manager lookup](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/java/com/facebook/react/uiapp/RNTesterApplication.kt#L81). A second [iOS manager](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/NativeComponentExample/ios/RNTMyNativeViewManager.mm#L18) exports `RNTMyNativeView` with a smaller command surface. Preserve the resolved class and architecture per mount. Counting both as visible views would duplicate one position.

<a id="rn129"></a>

## RN129 · Select and reselect a tab

1. Record [keys, titles, symbols and IDs](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L60) for `components-tab`, `apis-tab` and `playground-tab`. [iOS creates controllers once](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L124). A changed key list logs an error. The same keys with different titles do not rebuild items. Verify the [accessibility identifier](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L165), spoken name and selected state independently.
2. From an example, tap its current tab, then another. [The delegate](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L191) can emit a key and vetoes immediate selection. [JS validates the key](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L343) and [dispatches](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L161). [The reducer](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterNavigationReducer.js#L71) clears the example and deep link, opening `PlaygroundExample` only for the playground action. Reselection can change content while the same tab stays selected.
3. Trace `selectedTab` back to the [shared child container](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L176). Unknown keys leave it in place. Verify its parent and frames before and after a move, including [window detach](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L87). Missing emitter or missing JS return must leave the transition unconfirmed.

<a id="rn130"></a>

## RN130 · Window and bar boundaries on iOS

Compare [heights](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L111) `599` and `600`, with and without a deep link. Only the smaller height with [`hadDeepLink`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L302) requests hidden bars. [iOS `18` or later](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L134) uses a controller call without animation. Older versions change the bar's hidden property. Observe the resulting frame.

The [bottom bar test](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L216) requires visibility, width at least the bounds width and maximum Y at least the bounds maximum Y. Use these derived examples in `top, left, bottom, right` order. Both side insets pass through.

| Condition | Input | Event candidate |
| --- | --- | --- |
| Bottom bar, below [floors](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L26) | `49,3,64,7` | `50,3,65,7` |
| Bottom bar, above floors | `51,3,84,7` | `51,3,84,7` |
| Hidden or fails a dimension | `0,3,84,7` | `16,3,0,7` |
| Same, nonzero top | `1,3,84,7` | `1,3,0,7` |

Start from [`0` insets](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L81). Recheck a [late emitter](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L205) with a selected view already in a window, then [repeated equal insets](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L234). Track [side and bottom padding on the outer view and top padding on the title wrapper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L349). The wrapper remains when the title is empty. Check the first row and last hittable control after rotation.

<a id="rn131"></a>

## RN131 · Android selection and the first layout

At the same boundary inspect [bar presence](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L374). With the bar present, [Components and APIs](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterNavbar.js#L132) lose active styling inside a module. Playground retains it. Verify [height `65`, icons `20×20` or `30×20` and the active top edge `2`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterNavbar.js#L159) under both themes, larger text and RTL. Compare label bounds, touch targets, focus order and actual selected semantics separately.

[Activity registration](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/java/com/facebook/react/uiapp/RNTesterActivity.kt#L66) and the [marker](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/java/com/facebook/react/uiapp/component/ReportFullyDrawnView.kt#L18) form a reporting path. Its first layout sets a flag before attempting to remove a reporter. With no matching activity, the same instance skips retry on later layouts. Require independent evidence of content, resources and the completed frame.
