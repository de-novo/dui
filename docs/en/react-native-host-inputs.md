English | [简体中文](../zh-CN/react-native-host-inputs.md) | [한국어](../ko/react-native-host-inputs.md)

# React Native fields at the host boundary

[UI map](react-native-ui.md) · [Host inputs](react-native-host-inputs.md) · [View configs](react-native-view-config.md) · [Screen checks](react-native-input-cases.md)

Start with `TextInput`. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/AndroidTextInputNativeComponent.js#L618) names `mostRecentEventCount`. The [wrapper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L287) supplies it. On iOS the [single-line](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTSingelineTextInputNativeComponent.js#L33) and [multiline](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTMultilineTextInputNativeComponent.js#L37) registrations accept an open object. Counting only the keys on their types would miss the [shared config](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTTextInputViewConfig.js#L21). Trace spelling, selection and actual delivery separately.

[RN `0.89.1`](react-native-entry.md) at `83347d9dad0e9049beaa0ed77826832534af0bc2` and [dui at the comparison point](https://github.com/de-novo/dui/tree/6df38f515b863cd27072c9e4193dffb2657abe2c/docs) set the scope. This is syntax and source evidence. No type checker, generator, target app or rendering host ran. [App-defined hosts](react-native-app-views.md) stay separate.

<a id="lookup"></a>

## Lookup order and counting rules

| Table | Rows | Interpretation |
| --- | --- | --- |
| [Hosts](../evidence/react-native/0.89.1/inputs/hosts.tsv) | 28 | `10` registry getters, `3` text class registrations and `15` Codegen calls. Use [branch names](../evidence/react-native/0.89.1/native/branches.tsv) to select the OS. |
| [Declarations](../evidence/react-native/0.89.1/inputs/declarations.tsv) | 397 | `323` field names across `23` files. Join `NH` by declaration. `382` survive in at least one host. |
| [Placements](../evidence/react-native/0.89.1/inputs/placements.tsv) | 3004 | One host and final field name. Trace its owner path, same-name public inputs per OS, attribute and listener sources. |
| [Changes](../evidence/react-native/0.89.1/inputs/changes.tsv) | 167 | `158` replacements and `9` omissions. Follow earlier, replacement and final IDs independently. |

Use the generic argument at the call, or the [declared host type](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L81) for text. Follow imported aliases, read-only wrappers, spreads in order and explicit exclusions. `26` registrations enumerate fields. Open inputs remain unknown. Only `6` registrations across `4` files have a matching host annotation at the same path under the package's `types_generated`. The mirror column identifies the annotation only.
Against [public declarations](../evidence/react-native/0.89.1/props/owners.tsv), `195` reuse the same file, line and field. Another `167` share only a spelling and `35` have no public namesake. The two counts of `167` in this page describe different populations. A public entry next to a field merely shares a spelling on one [branch](react-native-views.md). `children`, `style`, events, refs and accessibility aliases can follow different channels. A dash means no match on that axis.

<a id="values"></a>

## Presence, domain and default

- `8` declarations lack an optional marker. Check `mode`, `mostRecentEventCount`, `drawerBackgroundColor`, `indeterminate`, both `refreshing` and both `renderState` fields. [The progress wrapper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.android.js#L51) supplies `true` for omitted `indeterminate`. [The drawer](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/drawerlayoutandroid/specs/AndroidDrawerLayoutNativeComponent.js#L53) names a color whose alias allows null. Presence and nullable values are separate.
- [Domain rules](react-native-values.md) give `132` finite, `2` mixed, `262` other shapes and `1` empty declaration before replacements. These describe syntax. Record numeric limits, coercions, environment defaults and actual rejection only with evidence at the relevant layer. Preserve the distinction between an absent key, explicit `undefined`, `null`, zero, empty string and a cleared prior value.
- Join [all `38` defaults](../evidence/react-native/0.89.1/values/native.tsv) at source and field. For [`WithDefault`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CodegenTypes.js#L42) read the nullable first argument and keep the second as a candidate. [`supportedOrientations`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/modal/specs/RCTModalHostViewNativeComponent.js#L121) has `5` array member choices. Its `portrait` marker alone cannot certify an observed array or orientation.

Check [configuration and event lookup](react-native-view-config.md) before assigning any [model destination](react-native-model.md). A missing spelling is a follow-up question. A supported cell requires independent output.
