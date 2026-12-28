English | [简体中文](../zh-CN/react-native-style-cases.md) | [한국어](../ko/react-native-style-cases.md)

# React Native style scenarios

[Style table](react-native-styles.md) · [Root conditions](react-native-entry.md#inputs) · [Observation and verification](react-native-ui.md#layers)

These are source-based comparisons for `0.89.1`. Capture the input, wrapper result, native value, geometry and picture separately. The [existing rules](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/inputs/react_native.rs#L7) consume facts. They cannot establish which facts the app chose. Missing observations remain `unverified`.

<a id="order"></a>

## RN06 · Add, override and remove one value

1. Start with opacity `0.8` and add a nested array with a false entry, a null entry and an opacity of `0`. [Flattening](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/flattenStyle.js#L23) visits objects in order. Expect `0`. Reverse the two objects. Expect `0.8`. Check that a later object replaces the whole `shadowOffset`, including the case where a member is missing.
2. Compare removing an entry with retaining an object whose opacity is `undefined`. [Composition](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/styles/composeStyles.js#L20) returns the other input for a nullish operand. The [attribute update path](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/ReactFabricPublicInstance/ReactNativeAttributePayload.js#L274) can turn explicit `undefined` into a clear and [restore earlier array values](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/ReactFabricPublicInstance/ReactNativeAttributePayload.js#L360). Confirm which update path ran. Compare a fresh mount with an update.
3. Capture [`enableNativeCSSParsing`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L28). Both [the JS fallback](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/featureflags/ReactNativeFeatureFlags.js#L417) and [native default](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L220) say `false`. Of 156 attribute names, 32 change route with the flag, 122 use a direct marker, `fontVariationSettings` has a processor and `shadowOffset` a size comparison. Check a transform, color and font variation on each available route before comparing native values.

<a id="touch"></a>

## RN07 · Parent and child touch targets

Fix an enabled parent, an enabled child and a point that falls inside both. Include a second point outside the child. Start with only [the prop](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L555), then only [the style](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L889). When both are present, record the actual native winner. The declaration order cannot choose it.

| `pointerEvents` | Parent eligible | Child eligible |
| --- | --- | --- |
| `auto` | Yes | Yes |
| `none` | No | No |
| `box-only` | Yes | No |
| `box-none` | No | Yes |

Compare [iOS hit testing](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L944) and [Android eligibility](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/PointerEvents.kt#L39) at [dispatch](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/view/ReactViewGroup.kt#L292). Check the winning target, propagation, focus and pressed appearance separately. [Flattening decisions](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L45) can change host identity even when the picture is identical.


<a id="selection"></a>

## RN08 · Selection and hovering

With `selectable=false`, compare absent [`userSelect`](https://reactnative.dev/docs/text-style-props#userselect), `none`, `auto`, `text`, `contain` and `all`. The [wrapper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L186) keeps the prop on omission, then [maps](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L560) the five explicit values to false, true, true, true and true. Repeat with `selectable=true` and a [nested text node](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L269). Check [iOS copy availability](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L429) and [the Android setter](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/ReactTextViewManager.kt#L322). Save the exact selected range. A boolean cannot establish whether selection was confined or expanded.

For [`cursor`](https://reactnative.dev/docs/view-style-props#cursor), compare `auto` and `pointer` on a rounded control with a pointing device. The [iOS path](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L1193) checks SDK availability and iOS 17 or later. Compare hover shape before and after a move. Keep touch-only observations and Android separate. Record cursor, eligible target and selected range independently from the insertion caret.

<a id="values"></a>

## RN09 · Similar values with different outcomes

| Probe | Expected handoff | Stop condition |
| --- | --- | --- |
| [Font weight](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L936) | Compare `600`, `"600"`, `semibold` and `regular`. [Text](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L191) stringifies numbers. The [Fabric parser](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/conversions.h#L236) falls back to regular for unrecognized strings. | The 9 unmatched names cannot be assigned approximate weights from spelling. Check actual face, advance and wrapping. |
| `ImageStyle.resizeMode` | Compare `repeat` with `cover` using a small asymmetric tile. Inspect [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L166) and [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ImageResizeMode.kt#L69). | `replacedContentFit` alone cannot encode tiling. Preserve scale, repeat phase, crop and edge tiles. |
| `direction=inherit`, `writingDirection=auto` | [Explicit skip handling](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/resolution/bindings.rs#L160) can return `inert`. | Observe the parent direction, text run and winning physical sides. A skip cannot establish the resolved direction. |

<a id="rtl"></a>

## RN10 · Logical and physical edges

Compare `paddingLeft` alone, then add `paddingStart` and reverse the declaration order. Run both directions with side swapping on and off. Use unequal inputs, then equal inputs, then remove the stronger input. Inspect [mapping](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/inputs/declarations/winners.rs#L22) and [rank checks](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/tests/react_native_styles.rs#L220). In RTL the candidate from `paddingLeft` starts at `paddingStart` when swapping is on and can move to `paddingEnd` when off. Preserve absent direction separately. Compare the inner content position with each side's computed width.
