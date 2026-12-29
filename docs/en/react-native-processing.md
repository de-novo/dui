English | [简体中文](../zh-CN/react-native-processing.md) | [한국어](../ko/react-native-processing.md)

# React Native style processing paths

[Style inventory](react-native-styles.md) · [Transform cases](react-native-transform-cases.md) · [Paint cases](react-native-paint-cases.md)

A string such as `matrix(1, 0, 0, 1, 12, 8)` can take a different path from a list holding the same six numbers. Record the spelling, raw shape, build mode, platform, feature flags, final receiver and winning value before comparing results. The [SDK inputs](react-native-entry.md#inputs) are pinned to `0.89.1`. The dui references use `fa6c72325f5b232645732ac771efe0eba8bd335b`. All runtime and pixel comparisons here remain `unverified`.

<a id="routes"></a>

## Pick the processing path

| Evidence | Rows | Scope |
| --- | --- | --- |
| [`attributes`](../evidence/react-native/0.89.1/processing/attributes.tsv) | 156 | Style spelling, owning paths, JS selector, both flag states, native candidates and rule destinations |
| [`fields`](../evidence/react-native/0.89.1/processing/fields.tsv) | 113 | Nested members, tuple slots and axis map entries under 15 style paths |
| [`terms`](../evidence/react-native/0.89.1/processing/terms.tsv) | 542 | Outer and nested alternatives, leaving dimension, color and animated sources as named boundaries |
| [`operations`](../evidence/react-native/0.89.1/processing/operations.tsv) | 16 | Transform names across the declaration, JS validation, array path, CSS path and dui readers |
| [`variants`](../evidence/react-native/0.89.1/processing/variants.tsv) | 33 | Font option, two shared conversion paths, platform text matches and mapped font tags |

1. For each of the 157 owner paths, follow its [attribute](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L83). The 156 names include 122 direct entries, 1 size comparison for `shadowOffset`, 1 unconditional `fontVariationSettings` processor and 32 gated entries. The gated set includes 18 colors and 4 pairs of background names. There are 12 distinct processor functions overall. A direct entry can still change later.
2. Both the [JS fallback](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/featureflags/ReactNativeFeatureFlags.js#L417) and [native default](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L220) for `enableNativeCSSParsing` are `false`. If enabled, the [selector](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L27) forwards gated inputs without these JS processors. Record the actual flag in both layers. A native parser may accept a different set of strings and arrays. A missing reference means only that this lookup found no direct counterpart.

3. Follow `style`, `member` and `alternative` together. A dot between numbers separates successive union choices counted from one. Tuple positions start at zero. `[]` means an element and vertical bars separate alternatives or alias steps. The field rows include 92 named members, 14 optional members, 5 tuple slots and 2 sides of a map entry. Folding only the 4 experimental background aliases gives 79 positions. Do not add these totals to the [outer choices](react-native-styles.md).
4. For `dui/` references use the pinned repository tree. Join the same path to the [candidate writes](../evidence/react-native/0.89.1/style/links.tsv). The [preparation function](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native.rs#L7) handles a limited set of inputs. A rule destination does not establish a valid value, a draw operation or a matching picture. Retain the source when conversion fails. Preserve a known winner outside the vocabulary as `unmodeledStyle`.

<a id="limits"></a>

## Boundaries to verify first

- Recheck the actual operation list for every [transform test](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/tests/react_native_transforms.rs#L20). Alignment, unit conversion, origin, order, matrix dimension and a rejected member can each change the result. The cited tests are existing source. They were not run here.
- Compare [aspect ratio and font axis tests](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/tests/react_native_styles.rs#L107) with the specific JS and native path in use. Preserve the font file, available axes and actual selected face. Color, shadow and layer comparisons require the final surface and clipping as well.
