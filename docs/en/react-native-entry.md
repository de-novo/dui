English | [简体中文](../zh-CN/react-native-entry.md) | [한국어](../ko/react-native-entry.md)

# React Native entry points on iOS and Android

[UI map](react-native-ui.md) · [Button case](#button) · [Platform conditions](#platform) · [Counting rules](#counts) · [Sources](#inputs)

<a id="button"></a>

## First difference on the same button

**RN01**. Use `Button` with title `Save`, a counting press handler, no color and no state overrides. Make one change at a time. These are source predictions. Verify each platform on its own before comparing the two viewers.

| Change | iOS | Android | Evidence to keep |
| --- | --- | --- | --- |
| [Initial tree](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L162) | `TouchableOpacity`, `Save` | `TouchableNativeFeedback`, `SAVE` | Compare [the outer touch target and inner text](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L258), accessible name, baseline and hit rectangle separately. |
| [Default layers](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L305) | Text `#007AFF`, size `18` | Background `#2196F3`, elevation `4`, radius `2`. Text `white`, weight `500`. | Both center text with margin `8`. Compare the role of each layer before comparing pixels. |
| [Set `color`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L224) to `#305060` | Text | Background | Check the truthiness test and array order. Record the same layer after removal. |
| [Set `aria-disabled` to `true`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L234) while `disabled` is absent | Text `#cdcdcd` | Text `#a1a1a1`, background `#dfdfdf`, elevation `0` | [Disabled styles](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L330) come last. Check the exposed state and count actual calls after a tap. |
| Then set `disabled` to `false` | Restore the text override | Restore the background override | Check the winning `disabled` value before forwarding. Look for `0` calls when disabled and `1` for a valid enabled tap. |

`disabled` takes the first non-null value from the explicit prop, `aria-disabled` and `accessibilityState.disabled`. Check omission separately from `false`. [An empty `aria-label`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L263) falls back to `accessibilityLabel`. `importantForAccessibility` changes from `no` to `no-hide-descendants`. Inspect focus and descendants on the native tree. A computed title alone cannot determine the spoken result.


<a id="platform"></a>

## Branches easy to conflate

| Input | First fork | Independent check |
| --- | --- | --- |
| `DrawerLayoutAndroid` | [Android drawer](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L106). [iOS fallback](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidFallback.js#L31) keeps an `UnimplementedView` and throws on open or close. | Separate visible children from drawer motion and command failure. |
| `ProgressBarAndroid` | [Android control](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.android.js#L59). [Other branch](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.js#L39) selects the same fallback view. | The [development border](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/UnimplementedViews/UnimplementedView.js#L31) precedes caller style. A red outline cannot prove progress. |
| [`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L55) | iOS returns `null` when `React.Children.count` is `0`. Android warns and returns `null`. | Compare empty and populated children, matching input ID and keyboard focus. An intentional empty return has no missing paint. |
| [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/SafeAreaView/SafeAreaView.js#L30) | iOS selects a native safe-area component. Android falls back to `View`. | Pin insets and parent padding. Record the content rectangle on each platform. |
| [`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageBackground.js#L83) | Outer view, inner image and children. | Vary `style` and `imageStyle` independently. Track the actual image bounds and overlap. |
| [`Animated.ScrollView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/components/AnimatedScrollView.js#L50) | Android takes the inverted path when both `refreshControl` and `style` are non-null. | Remove each input. Compare which node receives the transform. `scrollEventThrottle` starts at `0.0001` before the prop spread. |

[`TouchableNativeFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L263) and [`TouchableWithoutFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L228) both expect a single element to clone. Compare that child's hit area and forwarded handlers. Adding an extra layout box would corrupt the reference.


<a id="counts"></a>

## What the counts mean

The [runtime table](../evidence/react-native/0.89.1/entry/roots.tsv) covers `index.js` from the [first getter](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L34) through [late properties](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L430). Look up `name`, then `ios` or `android` and `member`. `role` is a reading aid. `warn` means the root calls `warnOnce`. It covers 8 names, including the first 5 platform examples above. Check the selected module for further warnings and applicability.

| Set | Count | Boundary |
| --- | --- | --- |
| `Components` | 38 | 26 primary screen entries, 6 experimental or unstable screen entries, 5 helpers and `EventEmitter`. `StatusBar` affects the system surface. |
| `APIs` | 60 | Follow environment, animation, input and native calls only where they can change the screen, accessible state or next action. Keep system dialogs separate. |
| [Late properties](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L422) | 2 | `Touchable` survives at runtime and in compatibility declarations. Reading `InteractionManager` fails under `__DEV__`. Neither enters the default declaration surface. |
| [Flow](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js.flow#L25), [default TypeScript](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/package.json#L33) | 339 | Each has 241 type exports and 98 value or namespace names. Exported names, categories, source module strings and local spellings agree. |
| [`react-native-legacy-deep-imports`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/types_DEPRECATED/index.d.ts#L73) | 417 | 392 distinct names. Of 85 names with a value, class or namespace declaration, 78 also occur among the 98. Keep overloads and type/value pairs. |

The [declaration table](../evidence/react-native/0.89.1/entry/declarations.tsv) keeps 1,095 occurrences across the 3 conditions. `root` locates the export. `source` follows stars to the named specifier or declaration, including [the list package](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/index.d.ts#L10). `kind` records syntax. A namespace can be type-only in use. `module` is relative to `source`. A dot marks a direct declaration. Resolve types only with the project's official toolchain.

The [module table](../evidence/react-native/0.89.1/entry/modules.tsv) follows 98 file-backed root accessors and [6 `Animated` getters](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedExports.js#L32) on 2 platforms. The local [`unstable_batchedUpdates` method](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L374) and development rejection have no target file. The file-backed set includes `Touchable`. The 208 choices reach 113 distinct files. 10 root accessors select a different file by platform. `unstable_VirtualView` and `VirtualViewMode` share a file. The 83 JSX openings across those files include inactive branches. A cloned child or a later factory can create output without a JSX tag here.


<a id="inputs"></a>

## Reproduce the lookup

Use [dui `e4dcf1f07`](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/scripts/platforms/reference/pins.json#L287) and the [`0.89` series](https://reactnative.dev/versions). Both application packages below report Git revision [`83347d9da`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/package.json#L29). Use the published archives for generated and compatibility declarations. Check `dist.integrity` from the registry and SHA-256 on the compressed bytes.

| Archive | Prefix | SHA-256 |
| --- | --- | --- |
| [`react-native@0.89.1`](https://registry.npmjs.org/react-native/-/react-native-0.89.1.tgz) | `rn/` | `283050926c8393ae21ce2479df2bde828c9dc51071c2c2a5d4295557c21573bc` |
| [`@react-native/virtualized-lists@0.89.1`](https://registry.npmjs.org/@react-native/virtualized-lists/-/virtualized-lists-0.89.1.tgz) | `lists/` | `60cfa879db4ed21db436d06f22de72725ad6de6f7fdfe97e788c2045a9e584ca` |
| [`flow-parser@0.336.0`](https://registry.npmjs.org/flow-parser/-/flow-parser-0.336.0.tgz) | `Flow` | `cc21cdb62e1cd6989ebd8adcf347456ba2a3da66a89aa131d67e0cbf3a039a95` |

1. [File manifest](../evidence/react-native/0.89.1/entry/files.tsv) covers the root `index.js` and `index.js.flow`, `Libraries`, `src`, `types_generated`, `types_DEPRECATED` and the lists package. Include files ending in `.js`, `.js.flow`, `.ts` or `.tsx`. `lines` counts newline-separated segments, including a terminal empty segment. Read 677 Flow and 324 TypeScript units with the [declared parser](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/package.json#L161) and `@babel/parser 7.29.21` respectively, for syntax only.
2. For these [platform files](https://reactnative.dev/docs/platform-specific-code), try the platform suffix, `.native.js` and `.js` in that order. Keep alternatives in `laterFiles`. `siblingDts` is a file-name match in the generated tree, first with the chosen suffix and then without. A dash means no entry here. Confirm custom [Metro resolution](https://metrobundler.dev/docs/resolution), conditions, actual import sites and native availability in the selected project.
3. Keep [the style inventory](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/rules/input/native-inputs/react-native.v1.json), public inputs, actual mounted nodes and painted output separate. Private subpaths, third-party packages and application-specific wrappers are outside the root count.
