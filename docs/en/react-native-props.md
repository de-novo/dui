English | [简体中文](../zh-CN/react-native-props.md) | [한국어](../ko/react-native-props.md)

# React Native screen props by component

[UI map](react-native-ui.md) · [Entry boundary](react-native-entry.md#counts) · [Per-component lookup](#inputs) · [Roles](#roles) · [Exceptions and checks](react-native-prop-cases.md)

To check `Pressable.style`, find `Pressable` and `style` in [positions](../evidence/react-native/0.89.1/props/positions.tsv). Follow `owners` to [declarations](../evidence/react-native/0.89.1/props/owners.tsv). Compare `earlier` and [composition edits](../evidence/react-native/0.89.1/props/edits.tsv) before using the callback form. The previous `View` field alone would miss the [pressed branch](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L363).

<a id="inputs"></a>

## Fields and required names

At [`0.89.1`](react-native-entry.md#inputs), 26 primary and 6 preview entries expose 3,275 distinct component and field pairs. Keep the 2 declared `ProgressBarAndroid` alternatives separate. The resulting 33 rows below account for 3,393 positions, including 118 repeated pairs. The 21 distinct required pairs occupy 23 positions. A required name can still have a missing value. No required names means only that the selected prop record has no mandatory field. A working control can need more.

| Declaration source and branch | Names | Required names | Composition edits |
| --- | --- | --- | --- |
| [`ActivityIndicator`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L67) | 118 | — | 1 |
| [`Button`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L160) | 25 | `title` | 0 |
| [`DrawerLayoutAndroid`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidTypes.js#L36) | 125 | `drawerPosition`, `renderNavigationView` | 1 |
| [`FlatList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L187) | 214 | `data` | 21 |
| [`Image`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L351) | 139 | — | 9 |
| [`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L386) | 141 | — | 11 |
| [`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L36) | 4 | `children` | 0 |
| [`KeyboardAvoidingView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L57) | 118 | — | 1 |
| [`experimental_LayoutConformance`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/LayoutConformance/LayoutConformance.js#L15) | 2 | `children`, `mode` | 0 |
| [`Modal`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L187) | 129 | — | 1 |
| [`unstable_NativeText`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L21) | 77 | — | 3 |
| [`unstable_NativeView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578) | 114 | — | 1 |
| [`Pressable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L183) | 130 | — | 8 |
| [`ProgressBarAndroid`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroidTypes.js#L70) · 1 | 119 | `indeterminate`, `progress`, `styleAttr` | 2 |
| [`ProgressBarAndroid`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroidTypes.js#L70) · 2 | 118 | `indeterminate`, `styleAttr` | 2 |
| [`RefreshControl`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/RefreshControl/RefreshControl.js#L97) | 124 | `refreshing` | 1 |
| [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578) | 114 | — | 1 |
| [`ScrollView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L832) | 178 | — | 4 |
| [`SectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L110) | 215 | `sections` | 21 |
| [`StatusBar`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L104) | 4 | — | 0 |
| [`Switch`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L115) | 124 | — | 1 |
| [`Text`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextProps.js#L260) | 74 | — | 2 |
| [`TextInput`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.flow.js#L1025) | 181 | — | 5 |
| [`TouchableHighlight`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L68) | 66 | — | 2 |
| [`TouchableNativeFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L65) | 62 | — | 1 |
| [`TouchableOpacity`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableOpacity.js#L77) | 62 | — | 2 |
| [`TouchableWithoutFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L123) | 55 | — | 1 |
| [`View`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578) | 114 | — | 1 |
| [`VirtualizedList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedListProps.js#L287) | 213 | `getItem`, `getItemCount` | 8 |
| [`VirtualizedSectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedSectionList.js#L109) | 217 | `getItem`, `getItemCount`, `sections` | 11 |
| [`unstable_VirtualView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L62) | 7 | — | 0 |
| [`unstable_VirtualColumn`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/column/VirtualColumn.js#L32) | 5 | `children`, `items` | 0 |
| [`unstable_VirtualRow`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/row/VirtualRow.js#L32) | 5 | `children`, `items` | 0 |

In [branches](../evidence/react-native/0.89.1/props/branches.tsv), `0` marks a single record. `1` and `2` follow union order. The count includes inherited names, conditional OS inputs and `Image.children`, whose declaration blocks content. See [callable forms](../evidence/react-native/0.89.1/props/facades.tsv) for `ref`. Standard React attributes, object members inside a field, method arguments and dynamically created props are outside this count.

<a id="roles"></a>

## Primary inspection by field

The 408 distinct names have 592 owner declarations. The counts use one primary role per name for navigation. Follow secondary effects separately. `disabled` affects state, accessibility and handling. `alt` can affect the accessible name and exposure. `hitSlop` affects touch geometry. `onTintColor` is a color and `onEndReachedThreshold` a threshold. The prefix alone cannot identify events.

| Role | Names | Owner declarations | Branch positions |
| --- | --- | --- | --- |
| `action` | 38 | 48 | 194 |
| `asset` | 11 | 11 | 21 |
| `content` | 13 | 33 | 56 |
| `edit` | 29 | 29 | 31 |
| `event` | 102 | 140 | 1259 |
| `identity` | 10 | 25 | 99 |
| `layout` | 42 | 50 | 143 |
| `motion` | 5 | 5 | 10 |
| `mount` | 14 | 23 | 152 |
| `observe` | 4 | 4 | 12 |
| `semantics` | 46 | 89 | 1138 |
| `slot` | 14 | 18 | 49 |
| `state` | 17 | 27 | 35 |
| `style` | 48 | 69 | 162 |
| `typography` | 15 | 21 | 32 |


<a id="review"></a>

## How to read and check the evidence

1. Start from [the package inputs](react-native-entry.md#inputs) and [dui `ee366263c`](https://github.com/de-novo/dui/blob/ee366263c40a5720e2959ef32c39a2ac33ba840f/docs/en/react-native-ui.md). Follow named imports and exports to the prop declarations. Use `ViewProps` for [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/SafeAreaView/SafeAreaView.js#L27) and [`unstable_NativeView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewNativeComponent.js#L15). Use the component parameter records for `unstable_VirtualView`, `unstable_VirtualColumn` and `unstable_VirtualRow`. Preserve the path through [the lists dependency](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/index.js#L27).
2. [Named links](../evidence/react-native/0.89.1/props/links.tsv) give 91 Flow and 89 generated references. Follow the written spreads, base records, intersections, literal keys and named `Omit` groups. Keep each union branch. In `positions`, `chain` lists Flow owners in order. A vertical bar separates simultaneous owners. `earlier` includes displaced and explicitly omitted sites for a name that remains. For removed names, check `edits` directly. A dash means absent in this lookup.
3. Of 63 distinct Flow edits, 35 replace an inherited spelling, 27 explicitly remove a field, and 1 retains both sides of an intersection. Reuse produces 122 occurrences. The generated declarations often express replacement with `Omit`. Compare by displaced owner and field. 588 of the 592 declaration sites remain in at least one branch. Trace the displaced `onClick`, `role`, `adjustsFontSizeToFit` and `onEndReached` before inferring platform behavior.
4. Both syntax paths yield the same field names, owner names and optional markers here. `need` records the property marker. `null` and `void` report direct Flow notation, including [maybe types](https://flow.org/en/docs/types/maybe/). `tsNull` and `tsUndefined` report the generated outer alternatives. `shape`, `refs`, `literals` and their `ts` counterparts describe the outer syntax. Preserve the sign in `tabIndex` values `0` and `-1`. Do not infer accepted values inside named references, type compatibility or runtime defaults.
5. `label` only detects `IOS`, `Android` or `TV` in the declaring owner. Treat it as a lead. For example, both [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextProps.js#L48) and [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextProps.js#L120) declare `adjustsFontSizeToFit`. The later owner cannot establish the behavior of either OS.
