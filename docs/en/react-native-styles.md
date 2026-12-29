English | [简体中文](../zh-CN/react-native-styles.md) | [한국어](../ko/react-native-styles.md)

# React Native style declaration and conversion map

[UI map](react-native-ui.md) · [Screen props](react-native-props.md) · [Style scenarios](react-native-style-cases.md) · [SDK sources](react-native-entry.md#inputs) · [Style handoff](react-native-style-admission.md)

Use `0.89.1` and [dui `0d2c221f5`](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/rules/input/native.v1.json). Start with the component's declared style record. Look up its field in [receivers](../evidence/react-native/0.89.1/style/receivers.tsv), then use `path` in the [inventory](../evidence/react-native/0.89.1/style/inventory.tsv). Check the [value](../evidence/react-native/0.89.1/style/atoms.tsv) before following [writes](../evidence/react-native/0.89.1/style/writes.tsv) and [candidate destinations](../evidence/react-native/0.89.1/style/links.tsv). Preserve the actual input, direction, order and unresolved reason with the screen.

<a id="fields"></a>

## How the three counts fit together

| Record | Own paths after composition | Names in the complete record | Decision |
| --- | --- | --- | --- |
| [`ViewStyle`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L906) | 129 | 129 | Keep the later declaration for 7 repeated border widths. Both declarations say number. |
| [`TextStyle`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L1058) | 23 | 152 | Inherit 129. A text prop can still modify or consume a style. |
| [`ImageStyle`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L1069) | 5 | 133 | Inherit 128. Replace `overflow` with `visible` or `hidden`. Only the [view record](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L568) also contributes `scroll`. |

[164 declaration sites](../evidence/react-native/0.89.1/style/sites.tsv) give 157 owner paths after the repeated widths collapse. Across the 414 receiver positions, 257 reuse a view path. The 156 unique spellings match the [JavaScript style attribute table](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L83) exactly. One spelling, `overflow`, has 2 distinct owner paths. The 5 [override records](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/private/_StyleSheetTypesOverrides.js#L11) are empty. Recheck them on a new pin.

<a id="gaps"></a>

## Paths on only one side

The [existing snapshot](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/tests/react_native_0_89_1.json) matches all 157 paths. The [offline test](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/tests/react_native_sdk.rs#L45) already separates these differences. The registry's 163 inputs comprise 159 direct entries and [4 aliases](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/rules/input/native-inputs/react-native.v1.json). Of 166 paths in the union, 154 are on both sides. The OS columns below are line numbers from [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.ios.js#L193) and [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.android.js#L212) base view configurations. A dash indicates no direct spelling there.

| Path | Set | iOS | Android | Candidate properties |
| --- | --- | --- | --- | --- |
| `TextStyle.userSelect` | `sdk-only` | — | — | 0 |
| `ViewStyle.borderBlockEndWidth` | `registry-only` | 271 | — | 4 |
| `ViewStyle.borderBlockStartWidth` | `registry-only` | 267 | — | 4 |
| `ViewStyle.borderBlockWidth` | `registry-only` | 248 | — | 5 |
| `ViewStyle.borderInlineColor` | `registry-only` | — | — | 2 |
| `ViewStyle.borderInlineEndColor` | `registry-only` | — | — | 2 |
| `ViewStyle.borderInlineEndWidth` | `registry-only` | — | — | 5 |
| `ViewStyle.borderInlineStartColor` | `registry-only` | — | — | 2 |
| `ViewStyle.borderInlineStartWidth` | `registry-only` | — | — | 5 |
| `ViewStyle.borderInlineWidth` | `registry-only` | — | — | 5 |
| `ViewStyle.cursor` | `sdk-only` | 211 | — | 0 |
| `ViewStyle.pointerEvents` | `sdk-only` | 240 | 387 | 0 |


[The inheritance check](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/inputs/react_native.rs#L22) excludes these 9 registry-only names from child lookup. In the archive, a case-insensitive spelling search of 3,815 source files found the 3 block widths in the iOS configuration and [view header](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Views/RCTView.h#L105) only. No inline match appeared. The scan covered `Libraries`, `src`, `React`, `ReactApple`, `ReactCommon` and `ReactAndroid`, with extensions `js`, `flow`, `ts`, `cpp`, `c`, `h`, `hpp`, `kt`, `java`, `mm`, `m`, `swift`, `kts` and `xml`. Generated code and dynamic names can differ. Verify block colors separately. [They are declared](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L848).

<a id="values"></a>

## Value boundaries before conversion

[Atoms](../evidence/react-native/0.89.1/style/atoms.tsv) follow outer unions and unparameterized named aliases until a record, collection, tuple, primitive or unresolved reference. Of 157 paths, 34 have finite outer spellings, 49 combine a named literal with open alternatives and 74 require shape checks. A string alternative for a dimension does not validate every string. Compare [typed tokens](../evidence/react-native/0.89.1/style/tokens.tsv) with each rule's `values` and `skip` before projecting any style.

| Domain | Evidence | Interpretation |
| --- | --- | --- |
| `finite` | 165 rows. 142 token hits, 2 explicit skips, 10 absent tokens and 11 with no registry key. | The previous 32 paths and 152 spellings match. Add `cursor` and `includeFontPadding`, then separate 9 numeric weights from their string forms. |
| `mixed` | 49 `auto` occurrences in [dimensions](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L41). 32 hits. | The remaining 17 belong to `maxHeight`, `maxWidth` and 15 padding names. Check each receiver with 0, a percentage, `auto` and removal. |
| `shape` | 74 paths | Follow nested fields, units and processors. An empty token list cannot establish acceptance or rejection. |

<a id="model"></a>

## What reaches the registry

[240 write definitions](../evidence/react-native/0.89.1/style/writes.tsv) use 20 converter kinds. [278 input and property pairs](../evidence/react-native/0.89.1/style/links.tsv) also include 4 alias destinations and 34 possible mirrored destinations. There are 244 pairs after removing the registry-only inputs. All [96 model properties](../evidence/react-native/0.89.1/style/properties.tsv) still have a declared route. Read `hostNames` as property-level context across platforms. It cannot verify a React Native input. The [support matrix](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/rules/support-matrix.v1.json) and [saved Yoga results](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/.github/pr-evidence/react-native-layout/README.md) use different evidence.

Paths beginning with `dui/` use the recorded dui commit. `rn/` uses the published package. A dash marks no record in this comparison. `group` distinguishes `both`, `alias`, `sdk-only` and `registry-only`. Preserve each conditional write, including its units, precedence, value mapping, automatic behavior and default markers. A hit in the keyword dictionary only confirms the spelling. Check the original input type and selected converter. No product tests, app builds or viewers were run for this audit.
