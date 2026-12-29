English | [简体中文](../zh-CN/react-native-prop-cases.md) | [한국어](../ko/react-native-prop-cases.md)

# React Native prop checks that change a screen

[Component lookup](react-native-props.md#inputs) · [Source declarations](../evidence/react-native/0.89.1/props/owners.tsv) · [Overrides](../evidence/react-native/0.89.1/props/edits.tsv) · [Observation boundaries](react-native-ui.md#layers)

These are proposed comparisons for `0.89.1`. Keep the source prediction, actual caller, platform event and rendered result in separate records. Hold platform, direction, layout, assets, data and clock fixed while changing one input. All device results here remain `unverified`.

<a id="press"></a>

## RN02 · One action and two declarations

[`ViewProps`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578) combines [pointer `onClick`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L112) and [Android `onClick`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L395). The names agree. The event references differ, `PointerEvent` and `GestureResponderEvent`. [`Pressable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L183) also removes `onMouseEnter` and `onMouseLeave` from the inherited prop set. It exposes `onHoverIn` and `onHoverOut`. The [internal handler spread](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L356) follows the forwarded props. Keep the handler actually attached to the target.

| Check | Predicted split | Capture independently |
| --- | --- | --- |
| [Pressed feedback](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L243) | Compare static and function forms of `children` and `style`. Press, release inside, then repeat and cancel. | Record visible label, background and handler order. A `testOnly_pressed` preview proves no gesture. |
| [Click with an own `pointerType`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L531) | The click path returns early even if the value is empty. | Count pointer, release and click separately. Expect no extra `onPress` from that click. |
| [Non-pointer activation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L538) | A different `currentTarget` and `target` stops propagation here. A matching enabled target can call `onPress`. | Compare inner and outer counts with and without `disabled`. Keep screen-reader focus, action and callback separate. |

For `importantForAccessibility`, [the touchable declaration](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L74) and [the Android declaration](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewAccessibility.js#L271) meet in an [intersection](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L124). Keep both declaration IDs for all 4 affected positions. Compare `no` with `no-hide-descendants` on a child containing a focusable label. Record the prop the [clone receives](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L269) and the final focus order.


<a id="progress"></a>

## RN03 · Progress and visibility

[The public Android declaration](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroidTypes.js#L20) couples `styleAttr` and `indeterminate`. With `false` the style is `Horizontal` and `progress` is required. With `true` there are 7 named styles and the branch has no `progress` field. Exercise `0`, `0.0009`, `0.001`, `0.5` and `1`. Keep a negative value, a value above `1` and a contradictory style separate as out-of-contract probes.

The [wrapper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.android.js#L49) supplies `Normal`, `true` and `true` for omitted or undefined style, indeterminacy and animation. The [native spec](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/progressbarandroid/specs/ProgressBarAndroidNativeComponent.js#L25) supplies progress `0`. The [Android container](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ProgressBarContainerView.kt#L41) multiplies by [`1000`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ProgressBarContainerView.kt#L82) and converts to an integer. Expect inputs to the platform setter of `0`, `0`, `1`, `500` and `1000`. Measure final fill independently. Toggle `animating` and check the child's `INVISIBLE` flag, retained box and surrounding layout separately.

<a id="presence"></a>

## RN04 · Missing, empty and present

Across 592 owner declarations, 511 show a direct nullable or null alternative in Flow and 4 show an outer `null` in generated TypeScript. Named references can carry additional alternatives. Compare caller diagnostics with the project's own compiler and lock. Check the two mandatory names [`FlatList.data`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L41) and [`DrawerLayoutAndroid.drawerPosition`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidTypes.js#L58) with omission, `undefined` and `null` first. Both generated records explicitly include `undefined`. For the drawer compare `left` and `right` with the [forwarded value](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L110) and actual edge.

For [list counts](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L541), distinguish no array-like input, an empty array and 5 items across 2 columns. The expected row counts here are 0, 0 and 3. Check the empty component, last partial row, item keys and actual mounted window. With 0 rows, the list can still yield visible header, footer and empty content.


<a id="image"></a>

## RN05 · Children and refs

[`Image.children`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L324) is optional and has Flow `empty`. The generated declaration uses `never` alongside `undefined`. With an otherwise valid local image, compare no child, `null`, `false` and a text element. Both [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.ios.js#L183) and [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L185) guard against a non-null child, including `false`. Android also rejects simultaneous `defaultSource` and `loadingIndicatorSource`. Separate rejection from a failed image load. [`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L386) replaces the child and style fields. Verify a visible overlay and the image layer separately.

[Call signatures](../evidence/react-native/0.89.1/props/facades.tsv) distinguish 15 entries with a separate `ref`, 2 through a host signature, 1 with `ref` already in the record, 9 class paths, 1 indirect type and 4 without an explicit ref here. [`TextInput`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L899) passes the caller's ref as [`forwardedRef` after the spread](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L954). Confirm the actual focused host after remount and each platform's keyboard and selection. A ref declaration adds no visible box.
