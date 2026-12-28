English | [简体中文](../zh-CN/react-native-transform-cases.md) | [한국어](../ko/react-native-transform-cases.md)

# React Native transform scenarios

[Operation lookup](../evidence/react-native/0.89.1/processing/operations.tsv) · [Processor choice](react-native-processing.md#routes) · [Evidence](react-native-ui.md#layers)

Use the `0.89.1` pin. The [declared object arms](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/private/_TransformStyle.js#L49) and [development checks](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L159) both name 14 operations. The processed native array also recognizes `scaleZ`. The native string conversion also recognizes `translate3d`. These 16 names form the lookup. `stringCase` marks a named JS parsing branch. Other keys can reach the [generic branch](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L154). A dash alone does not reject an operation.

<a id="order"></a>

## RN23 · Reverse two operations

Use a fixed `200 × 80` box with center origin, no ancestor transform and a marker `4` units right of center. Translate right by `10%` and scale by `2`. The [translation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/Transform.cpp#L179) resolves against the box width. The [matrix product](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewProps.cpp#L558) and [multiplication](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/Transform.cpp#L359) put the rightmost operation first on a point. The [dui list reader](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/transforms.rs#L251) reverses once. Keep the stored order and the order applied to a point separately.

| Declared order | Width | Marker displacement from center |
| --- | --- | --- |
| `translateX` → `scale` | 200 | `4 × 2 + 20 = 28` |
| `scale` → `translateX` | 200 | `(4 + 20) × 2 = 48` |
| `translateX` → `scale` | 100 | `4 × 2 + 10 = 18` |
| `scale` → `translateX` | 100 | `(4 + 10) × 2 = 28` |

These are calculated probes. Compare the original frame, projected corners, painted marker, clipping and hit target independently. Repeat with a negative translation, zero scale, a fractional frame and a missing animated sample. Keep an unknown animation time unresolved.

<a id="matrix"></a>

## RN24 · Change the matrix shape

Compare a translation of `12` and `8` in equivalent encodings. Start with an identity matrix, change the translation and verify a point independent of the transform reader. The [public guide](https://reactnative.dev/docs/transforms) describes 16 column-major entries. Keep the other forms as source-specific branches.

| Input | SDK source path | dui reader boundary |
| --- | --- | --- |
| 6 | [Native string](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L614) expands the CSS matrix. The [development array check](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L206) rejects this count. | The [common reader](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/transforms.rs#L18) accepts a numeric list of this size. Keep raw text separate. |
| 9 | [Processed array](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L370) expands an independent matrix to 16 entries. Indices `6` and `7` move to `12` and `13`. | Preserve the source as a conversion gap. Dropping the last row loses information. |
| 16 | The single processed array copies all entries. Add a scale alongside it to exercise the multi-operation rejection. | Check the full `matrix3d` payload, homogeneous component and projection separately. |

<a id="axes"></a>

## RN25 · Keep units, origins and rejection together

- [Translation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L73). Compare one length in a string, a pair of numbers or percentages, and a third length of `5px`. The JS string path can supply a zero second axis or normalize `translate3d` into a triple. The development check allows 2 or 3. [Processed native translation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L526) requires exactly 2. [Native string conversion](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L262) has a separate depth path. The [dui preparation](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L33) requires a pair for raw `translate` and maps numbers to `dp`. It does not tokenize a whole transform string.
- [Origin](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransformOrigin.js#L26). Compare `top right` with `100% 0% 0px` in the string path. For arrays test two entries, a complete three-entry form and a percentage on the depth axis. Both [native array reading](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L688) and [dui origin preparation](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L122) require numeric depth for raw triples. Check [the default center](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L99), explicit corners and a nonzero depth under a projected rotation.
- [Angles and perspective](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L235). Compare `90deg` and `1.57079632679rad`, a unitless angle, and perspective `-1`, `0` and `1`. The JS development perspective guard rejects zero. The [dui reader](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/transforms.rs#L77) requires a positive distance. Do not infer a projected image from a numeric type check.
- [Whole list](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L63). Probe empty, 64 and 65 entries, two keys on one operation and an invalid last member. Preserve the input, reason, origin and earlier valid entries as evidence. A shorter list cannot stand in for a failed conversion. Existing [failure tests](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/tests/react_native_transforms.rs#L99) record these expectations for selected forms. No SDK, converter or viewer was run.
