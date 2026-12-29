English | [简体中文](../zh-CN/react-native-view-config.md) | [한국어](../ko/react-native-view-config.md)

# React Native view attributes and event registrations

[UI map](react-native-ui.md) · [Host inputs](react-native-host-inputs.md) · [View configs](react-native-view-config.md) · [Screen checks](react-native-input-cases.md)

For [the host inputs](react-native-host-inputs.md), compare three separate facts. A field can be present on the JS type. A selected view configuration can list the key or a listener. A native writer can change geometry, pixels or semantics. The tables support the first two source checks. All actual deliveries are `unverified`.

<a id="static"></a>

## Static registrations

[`NativeComponentRegistry.get`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/NativeComponentRegistry.js#L55) consults a runtime provider. Without its result, native lookup is preferred outside bridgeless mode. [Native reflection](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/getNativeComponentAttributes.js#L40) and the supplied static config can differ. Record which one was available, the selected one, verification flags and any diagnostic. [Text classes](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L82) call the static composer directly. Virtual and selectable text have fallback branches.

[Static index](../evidence/react-native/0.89.1/inputs/static.tsv) lists `963` rows by layer, OS, kind and key. The [composer](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/ViewConfig.js#L27) merges attributes and both event dictionaries separately, with the partial key last. Of `491` partial rows, `68` restate base keys in the same dictionary. The `2` entries for `RCTTextEffect` have no primary OS route here. Nested [style processing](react-native-processing.md) has its own inventory.

| Base | Attributes | Direct events | Phased events | Attribute names unique to this base |
| --- | --- | --- | --- | --- |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.ios.js#L434) | 195 | 8 | 22 | 24 |
| [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.android.js#L462) | 210 | 16 | 21 | 39 |

The `171` common attribute names need independent value checks. [`ConditionallyIgnoredEventHandlers`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/ViewConfigIgnore.js#L39) contributes keys on iOS. [Gesture annotations](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/ViewConfigIgnore.js#L19) mark objects that may be injected. Keep the `4` annotated rows separately identifiable. Never infer installed gesture support or an event from a registration.

<a id="templates"></a>

## Codegen inputs

[Template candidates](../evidence/react-native/0.89.1/inputs/codegen.tsv) cover `78` local fields across the `15` specs, including specs with no new fields. From [the official generator](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L68), `44` ordinary attributes, `19` color attributes and `1` color array require different processing. Trace `12` direct and `2` phased registrations through [name conversion](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L183), [conditional attributes](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L281) and [registration names](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L216). Read `attributePlatform` only within the selected host's OS.
Check the [actual build products](https://reactnative.dev/docs/the-new-architecture/using-codegen) before accepting a candidate. `9` specs set `interfaceOnly`. The [descriptor generator](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateComponentDescriptorH.js#L85) skips those definitions. The [untransformed runtime helper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/codegenNativeComponent.js#L40) has a separate name and lookup path. Keep the chosen name alongside [manager evidence](react-native-views.md#ledger).

<a id="cross"></a>

## What a missing key means

[Configuration comparison](../evidence/react-native/0.89.1/inputs/config.tsv) has `35` host and OS pairs on selected routes and `3` rows without such a route. `19` pairs use authored partial configs and `16` use template candidates. Expand named [placements](../evidence/react-native/0.89.1/inputs/placements.tsv) over the selected OSes. The `3900` positions split by exact name as follows. Open input types have no enumerated positions.

| Attribute | Listener | Positions | Next check |
| --- | --- | --- | --- |
| Y | — | 2049 | Setter, processor, layout or native state |
| Y | Y | 655 | Registration and delivery for one event |
| — | Y | 536 | Direct, bubble or capture listener |
| — | — | 660 | Wrapper consumption, platform filter, child channel or unresolved path |

These counts measure name correspondence. Apply [the screen checks](react-native-input-cases.md) before reporting a gap. No row establishes native execution, model coverage or pixel fidelity.
