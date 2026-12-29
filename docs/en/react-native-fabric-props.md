English | [简体中文](../zh-CN/react-native-fabric-props.md) | [한국어](../ko/react-native-fabric-props.md)

# From a mobile prop to a Fabric field

[UI map](react-native-ui.md) · [Fabric fields](react-native-fabric-props.md) · [Values and resets](react-native-fabric-defaults.md) · [Cases](react-native-fabric-cases.md) · [Unmatched names](react-native-key-routes.md)

Start with `includeFontPadding` on Android. The same name can select 2 defaults inside one text input. Compare the [paragraph and input fields](react-native-fabric-defaults.md#padding), the serialized difference, the mounted padding and the baseline in that order. A single default next to the public name would hide the cause of a shifted line.

## Find a field

1. Look up the exact spelling in [names](../evidence/react-native/0.89.1/fabric/names.tsv). Follow the `FC` references in `fields`. Keep every owner until the node is known. For `numberOfLines`, `FC019` and `FC183` can both apply to Android input. `FC120` belongs to a paragraph.
2. Follow a [registration](../evidence/react-native/0.89.1/native/bindings.tsv) to a [node](../evidence/react-native/0.89.1/fabric/nodes.tsv) by `descriptor` and its `FN` number to a [profile](../evidence/react-native/0.89.1/fabric/paths.tsv). Expand each [type](../evidence/react-native/0.89.1/fabric/types.tsv) in `hierarchy` for constructors and `dispatch` for explicit setter calls. Resolve the profile first, then follow `alias`. A type alias contributes no extra fields.
3. Match `owner`, `sourceScope` and `key` in [fields](../evidence/react-native/0.89.1/fabric/fields.tsv). Check `declaration`, then the chosen branch. Record [Android writes](react-native-android-writes.md) or [iOS reads](react-native-ios-writes.md) independently. Use the [render pipeline](https://reactnative.dev/architecture/render-pipeline) to separate layout, mounting and the visible frame.

## What the names establish

The index keeps 638 spellings from both directions. Of 425 raw keys, 355 occur under one owner, 61 under 2, 8 under 3 and `removeClippedSubviews` under 4. The other 213 index entries have no literal key in this scan. The rows below overlap. Each count uses distinct final names within its column.

| Source | Names | Same raw key | No exact match |
| --- | --- | --- | --- |
| [Public props](../evidence/react-native/0.89.1/props/owners.tsv) | 408 | 228 | 180 |
| [Host declarations](../evidence/react-native/0.89.1/inputs/declarations.tsv) | 323 | 243 | 80 |
| [SDK style names](../evidence/react-native/0.89.1/style/inventory.tsv) | 156 | 153 | 3 |
| [Android annotations](../evidence/react-native/0.89.1/android/setters.tsv) | 253 | 239 | 14 |
| [Android base delegate](../evidence/react-native/0.89.1/android/base.tsv) | 53 | 46 | 7 |
| [iOS member lookup names](../evidence/react-native/0.89.1/ios/members.tsv) | 147 | 134 | 13 |

`roles` combines public and host classifications. `stylePaths` preserves scope, including both uses of `overflow` in 157 SDK paths. `registryPaths` follows the [style aliases](react-native-styles.md). `candidates` follows [96 model properties](../evidence/react-native/0.89.1/style/properties.tsv) through `allPaths`. Verify the [actual conversion](react-native-model.md) before using one. Of the raw keys, 36 have no matching public, host or SDK style name. This includes expanded border names.


Check [image fit on iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.ios.js#L193) and [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L303) for `objectFit` becoming `resizeMode`. [Text](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L198) handles `userSelect` as `selectable` and `verticalAlign` as `textAlignVertical`. [Input](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L549) has its own alignment step. For the 9 registry-only border paths, start with style admission and the resolved edge. Keep an unobserved edge unresolved.

## Which type a node can use

Of 28 registration rows, 27 reach 25 descriptor names here. The scroll pair and the single and multiline input pair each share a name. No matching node was found for `VirtualViewExperimental`. The other 3 of 28 node declarations are `RawText`, `RootView` and `UnimplementedView`. Keep internal nodes for text, root constraints and placeholders. The debugging overlay stays in the inventory only.

The 50 paths expand header choices. Use `android` with the Android headers and `cxx` with the common C++ aliases used in the iOS comparison. Respect source directory restrictions for nodes. A shared or generated header gets both substitutions even when [registration or mounting](react-native-views.md) excludes an OS. Check the actual target, included headers, registration and mounted class before using any path.

For [horizontal content](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/scrollview/platform/android/react/renderer/components/scrollview/AndroidHorizontalScrollContentViewShadowNode.h#L21) follow `ViewProps`. The generated `AndroidHorizontalScrollContentViewProps` and `VirtualViewExperimentalProps` never occur in these node hierarchies. For [selectable text](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/text/SelectableParagraphShadowNode.h#L19) follow `ParagraphShadowNode`. Count each owner and spelling once. `repeatedCtor` and `repeatedSetter` flag the same key at multiple levels. The lists describe membership, without an evaluation order.

## Reproduce the inventory

Use dui `924afe703ff0d9ac8cea316a573d6d3998a88469` and RN `83347d9dad0e9049beaa0ed77826832534af0bc2`. Extract [react-native@0.89.1](https://registry.npmjs.org/react-native/-/react-native-0.89.1.tgz) as `rn/`. Its SHA-256 is `283050926c8393ae21ce2479df2bde828c9dc51071c2c2a5d4295557c21573bc`. Of 97 files cited by the type, field and node tables, 93 match that commit byte for byte. Only the archive contains the other 4 under `React/FBReactNativeSpec/react/renderer/components/FBReactNativeSpec/`. Use `Props.h`, `Props.cpp`, `ShadowNodes.h` and `ShadowNodes.cpp` there. Check a project's own [generated output](https://reactnative.dev/docs/the-new-architecture/using-codegen) separately.

Start at [core](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/core/Props.h#L60) and component `*Props.h` files. Exclude tests, TV, legacy interop and the [forwarding header](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/rncore/Props.h). Count 27 handwritten type records and 15 generated classes. Follow mobile `*ShadowNode.h` and generated aliases. Exclude abstract helpers. Remove comments, expand grouped names and compare the literal lookup, initializer and setter separately. The check is lexical. No preprocessing, type check, execution, drawing or support decision followed.
