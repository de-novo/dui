English | [简体中文](../zh-CN/react-native-views.md) | [한국어](../ko/react-native-views.md)

# React Native components and mobile views

[UI map](react-native-ui.md) · [Find a component](#cases) · [Evidence](#ledger) · [Names](#names) · [Limits](#limits)

Start with [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/SafeAreaView/SafeAreaView.js#L30). Android lists a [manager](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/shell/MainReactPackage.kt#L151) and a [descriptor](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/jni/react/newarchdefaults/CoreComponentsRegistry.cpp#L66). The public wrapper still selects `View` there. Counting registrations would give this screen an unjustified safe inset. Follow the selected branch, then compare the mounted result independently.

<a id="cases"></a>

## Find a screen change for every entry

Each of the 32 [entries](react-native-props.md#inputs) has an iOS and an Android row, including a null result, a system effect or a child supplied by the caller. Start with the linked case and check [the branch pair](../evidence/react-native/0.89.1/native/branches.tsv). Case counts cannot establish support.

| Case | Entry |
| --- | --- |
| [RN01](react-native-entry.md#button) | `Button` |
| [RN03](react-native-prop-cases.md#progress) | `ProgressBarAndroid` |
| [RN04](react-native-prop-cases.md#presence) | `FlatList` |
| [RN11](react-native-value-cases.md#modal) | `Modal` |
| [RN12](react-native-value-cases.md#press) | `Pressable` |
| [RN16](react-native-value-cases.md#spin) | `ActivityIndicator` |
| [RN17](react-native-event-cases.md#switch) | `Switch` |
| [RN18](react-native-event-cases.md#edit) | `TextInput` |
| [RN21](react-native-event-cases.md#window) | `VirtualizedList` |
| [RN31](react-native-view-cases.md#view) | `unstable_NativeView`, `View` |
| [RN32](react-native-view-cases.md#text) | `unstable_NativeText`, `Text` |
| [RN33](react-native-view-cases.md#touch) | `TouchableHighlight`, `TouchableNativeFeedback`, `TouchableOpacity`, `TouchableWithoutFeedback` |
| [RN34](react-native-view-cases.md#drawer) | `DrawerLayoutAndroid` |
| [RN35](react-native-window-cases.md#keyboard) | `KeyboardAvoidingView` |
| [RN36](react-native-window-cases.md#inset) | `InputAccessoryView`, `SafeAreaView` |
| [RN37](react-native-window-cases.md#bar) | `StatusBar` |
| [RN38](react-native-window-cases.md#scroll) | `RefreshControl`, `ScrollView` |
| [RN39](react-native-collection-cases.md#section) | `SectionList`, `VirtualizedSectionList` |
| [RN40](react-native-collection-cases.md#rules) | `experimental_LayoutConformance` |
| [RN41](react-native-collection-cases.md#virtual) | `unstable_VirtualView` |
| [RN42](react-native-collection-cases.md#collection) | `unstable_VirtualColumn`, `unstable_VirtualRow` |
| [RN43](react-native-collection-cases.md#image) | `Image`, `ImageBackground` |

<a id="ledger"></a>

## Read the evidence in order

Use the [locked packages and revision](react-native-entry.md#inputs) for `0.89.1`. Locations use the same `rn/` and `lists/` roots. `|` separates alternatives or positions within TSV cells. `-` marks absence inside that column's search.

| Evidence | Unit | How to use it |
| --- | --- | --- |
| [Branches](../evidence/react-native/0.89.1/native/branches.tsv) | 64 | Join `entry` and `platform` to the first file. `bindings` names possible principal hosts across conditions, excluding optional decorators, overlays for diagnostics, item contents and arbitrary children. Match `descriptors` by position. |
| [Composition](../evidence/react-native/0.89.1/native/positions.tsv) | 123 | 35 entry files and 11 selected supporting files. 113 opening tags, 7 clones, 2 collection factories, 1 animation factory. Read named props and 68 spread positions in order. Resolve each `...` at its call site. |
| [Named bindings](../evidence/react-native/0.89.1/native/bindings.tsv) | 28 | 15 codegen declarations, 10 registry calls, 3 direct class declarations. 10 names appear in both sets of branches, 8 only on iOS, 7 only on Android and 3 outside these principal paths. |
| [iOS](../evidence/react-native/0.89.1/native/ios.tsv) | 21 | 15 entries in the open source plugin, 3 factory registrations, 1 layout descriptor and 2 supplemental text descriptors. `Paragraph` occurs in two layers. |
| [Android descriptors](../evidence/react-native/0.89.1/native/core.tsv) · [managers](../evidence/react-native/0.89.1/native/android.tsv) | 20 · 18 | Default JNI providers and main package manager choices use different keys. Match 16 manager names across eager and lazy registration. Retain both scroll and text flag branches. |
| [Commands](../evidence/react-native/0.89.1/native/commands.tsv) | 27 | 18 names across 12 lists, 56 parameter positions including receiver references. Join by file and signature. The same command name can address a different input or refresh host. |


<a id="names"></a>

## Follow the name changes

1. Search the 653 `.js` files in the two [syntax inputs](react-native-entry.md#inputs) for direct calls spelled `codegenNativeComponent`, `NativeComponentRegistry.get`, `createReactNativeComponentClass`, `requireNativeComponent` and `codegenNativeCommands`. Of 42 calls, 12 provide command lists and 2 forward dynamic names through [component generation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/codegenNativeComponent.js#L73) and [class creation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/requireNativeComponent.js#L32). Keep the remaining literal names. Aliases, project dependencies and injected registrations need a separate search.
2. Compare `declared` with `viewConfigName`. [`Switch`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/switch/specs/SwitchNativeComponent.js#L61) specifies `RCTSwitch` and [`InputAccessory`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/inputaccessoryview/specs/RCTInputAccessoryViewNativeComponent.js#L22) specifies `RCTInputAccessoryView`. Inspect [generation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L442) and the actual [configuration provider](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/NativeComponentRegistry.js#L51). A static config, a native lookup and configuration verification are separate choices. Record the built path and flags.
3. [Fold names](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/componentregistry/componentNameByReactViewName.cpp#L18) after removing the `RCT` prefix. Both iOS text input names converge on `TextInput`. `RCTText` becomes `Paragraph`, `RCTVirtualText` becomes `Text`. Follow [iOS plugin selection](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/RCTFabricComponentsPlugins.mm#L19) alongside [direct registrations](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewFactory.mm#L97). A descriptor may supply layout or inline runs without a separate native view.
4. On Android compare [the lookup table](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/fabric/mounting/mountitems/FabricNameComponentMapping.kt#L15) with [the mount decision](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/jni/react/fabric/FabricMountingManager.cpp#L294). For horizontal scroll the candidate column follows the usual row layout. Recheck the final [flex direction](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/platform/android/react/renderer/components/view/HostPlatformViewProps.cpp#L128) even for a vertical declaration. Keep [manager conditions](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/shell/MainReactPackage.kt#L144) and the loaded package list.

<a id="limits"></a>

## Where to stop

`RCTTextEffect`, `DebuggingOverlay` and `UnimplementedNativeView` remain in the search even though these principal paths do not select them. The fallback in [RN34](react-native-view-cases.md#drawer) uses a JS wrapper. The only principal descriptor candidate missing from both selected registration sets is `VirtualViewExperimental`. Test its runtime configuration in [RN41](react-native-collection-cases.md#virtual). A matching name alone establishes neither registration in the built app nor a visible node.

Follow [render, commit and mount](https://reactnative.dev/architecture/render-pipeline) and [view flattening](https://reactnative.dev/architecture/view-flattening). Keep author identity, selected props and source ranges through conversion. Record observed view identity, parent, frame, clip, accessibility target and events separately. Compare only matched states with the [two viewers](react-native-ui.md#layers). No app or viewer ran. All native outcomes and viewer comparisons remain `unverified`.
