English | [简体中文](../zh-CN/react-native-catalog.md) | [한국어](../ko/react-native-catalog.md)

# React Native example screens on iOS and Android

[UI map](react-native-ui.md) · [Catalog](react-native-catalog.md) · [Route checks](react-native-catalog-cases.md) · [Visual checks](react-native-visual-tests.md)

Start with [`SwitchExample/basic`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L3). In [the module index](../evidence/react-native/0.89.1/catalog/modules.tsv) look up `SwitchExample` on each OS. In [the example index](../evidence/react-native/0.89.1/catalog/examples.tsv) select `basic`. Open the declaration, render site and test links. The same row can occur inside the module list and be selected alone. Those states have different ancestors, surrounding controls and back behavior.

At [the pinned revision](react-native-host.md), the [RNTester project](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L3) supplies concrete app cases for [#2241](https://github.com/de-novo/dui/issues/2241). This is a source inventory. No app was built or launched. All availability and pixel comparisons remain `unverified`. The two future demonstrations in [#2247](https://github.com/de-novo/dui/issues/2247) remain separate.

<a id="totals"></a>

## What the counts mean

| Source unit | iOS | Android | Interpretation |
| --- | --- | --- | --- |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L15) and [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L17) registrations | 85 | 81 | Components, APIs and playgrounds, including gated entries. |
| Retained UI modules | 70 | 68 | `32` and `29` component entries plus `38` and `39` API entries respectively. |
| All example positions | 658 | 628 | Count once per OS, registration and source position at maximum flagged population. |
| UI positions | 617 | 589 | Includes declarations another platform filter can suppress. |
| Inline examples | 514 | 486 | [Render in the list](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L57). |
| Individual cards | 49 | 48 | [Tap to select](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L45). |
| Only example | 20 | 21 | [Single example path](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L79). |
| Hidden in a list | 11 | 11 | [Explicitly hidden](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L69). |
| Other platform | 23 | 23 | [Skipped by the list renderer](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L39). |
| Acceptable named route | 307 | 325 | An independent dimension. Includes hidden and other-platform examples. |
| Targeted by a visual flow | 37 | 36 | [Requested crops](react-native-visual-tests.md) may repeat a target. |

The five module display rows partition `1206` UI positions. They share `707` distinct declaration line references and `684` render line references. Several screens may share a location. [Root binding counts](react-native-environment.md#examples) include helpers and are a different measure.

<a id="method"></a>

## Reproduce the boundary

1. Follow both lists and the [empty internal additions](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterListFbInternal.js#L13). Resolve relative imports, platform suffixes, named and default exports, local arrays, spreads, fixed maps and platform appends. Retain the registration condition and each [example flag](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/types/RNTesterTypes.js#L11). Treat `tester/` as `packages/rn-tester/` at revision `83347d9dad0e9049beaa0ed77826832534af0bc2`. No example code ran.
2. Keep a module if its subject affects a displayed control, layout, painting, accessibility, input, an OS surface or the environment changing the screen. Include [invalid style values](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/InvalidProps/InvalidPropsExample.js#L26) for visible failure checks. For other subjects retain only index, routing and counts. `diagnostic`, `system-api` and `sandbox` cover `28` registrations with `80` positions. Incidental controls do not make a network, timing or developer tool example a visual requirement.
3. Join by `os`, `key` and `ordinal` within this revision. Recheck the name and source across revisions. `formation` records how the item enters the array. `selectedWrapper` describes the singly selected parent. `inModule` assumes no active search. `directTests` and `captureIds` record explicit targets only. A dash means no value on that axis. Preserve inherited gates when projecting a smaller set.
