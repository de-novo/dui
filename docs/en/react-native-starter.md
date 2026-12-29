English | [简体中文](../zh-CN/react-native-starter.md) | [한국어](../ko/react-native-starter.md)

# React Native starter screen on iOS and Android

[UI map](react-native-ui.md) · [Release inputs](react-native-companions.md) · [Starter screen](react-native-starter.md) · [Popup menu](react-native-popup.md)

Open `rntester://example/NewAppScreenExample` through [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L62) or [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L72). The [only example](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/NewAppScreen/NewAppScreenExample.js#L21) is unnamed. A [module view](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L79) contains an outer `ScrollView` from the example and [another scroll view](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L65) inside the package. Measure both before attributing scrolling, clipping or padding to either.

<a id="inputs"></a>

## Inputs, assets and style owners

| Input | Source result and remaining check |
| --- | --- |
| [`templateFileName`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L49) | Defaults to `App.tsx`. Check inline weight, punctuation, emoji fallback and wrapping under the [`320` callout cap](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L170). |
| [`safeAreaInsets`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L51) | All four default to `0`. Top and physical left and right pad the [outer view](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L58). Bottom pads the scroll view style. Check parent insets separately. |
| [Appearance](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/Theme.js#L46) | Only `dark` chooses the dark palette. Compare [`6` color pairs](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/Theme.js#L16). [Text styles](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/Theme.js#L64) follow the theme color and may override it. |
| [Version](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L123) | [JS version](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Core/ReactNativeVersion.js#L28) is `0.89.1`. [The engine row](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L131) depends on `HermesInternal`. Its optional version read can be absent even with the row present. Record actual text. |

[Style positions](../evidence/react-native/0.89.1/companion/styles.tsv) include `47` fields in `11` starter style groups, `10` inline selections and `2` themed text branches. The remaining `4` menu container fields and `3` development fallback fields belong to the [popup](react-native-popup.md). These `66` records use `31` declared style paths and reach `33` distinct destination candidates. A dash for a palette cell means the row does not select a palette member. Conditional expressions are recorded by their input and branch.

<a id="rn121"></a>

## RN121 · Check the width boundary

Compare [window widths](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L55) `599`, `600` and `601`. [Card maximum](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L103) is `360` through `600` and `240` above it. Keep width distinct from the [shell height test](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L111). The [wrapping container](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L184) requests gaps of `12` and maximum width `800`. At full card width `240`, two cards need `492` and three need `744` before surrounding padding. Probe measured inner widths one unit on either side and exactly at each boundary. Record actual columns, spacing and order. These are conditional arithmetic checks.

<a id="rn122"></a>

## RN122 · Switch the image with the theme

[Both source images](../evidence/react-native/0.89.1/companion/assets.tsv) are `600 × 600`. Independent decoding with FFmpeg and ImageMagick agreed on RGBA bytes for each. The two alpha planes match exactly, with `251579` transparent, `11485` partial and `96936` opaque pixels each. Color bytes differ. Trace [the active asset](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L68) and [the requested height `80` and ratio `1`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L156) through scale and sampling. Change theme during scrolling. Require the new asset and palette together. A matching silhouette cannot detect a stale color.

<a id="rn123"></a>

## RN123 · Nested scrolling and larger text

Record the unmodified example first. For a separate component-level test use a long mixed-script file name and asymmetric insets. At default and enlarged text sizes check the outer viewport, inner scroll extent, content offsets, last reachable card, line breaks and focus reveal. Repeat in RTL. Do not silently apply the same insets to both scroll views. Track whether the engine row is absent or present before comparing vertical offsets.

<a id="rn124"></a>

## RN124 · Press, cancel and isolate the action

The [ordered destinations](../evidence/react-native/0.89.1/companion/links.tsv) have `12` entries. Match by source position, title, description and destination. The [render loop](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L93) uses the position as a key. Check child opacity `0.6`, [underlay](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L163), release and drag cancellation for the first and last cards. The [wrapper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L249) defaults to accessible. Check actual name, role, focus order and activation on both OSes. A visible URL target alone does not establish an announced link role.

A completed press [requests a development server action](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L27) via `POST` to `open-url`. Keep the intended target and blocked or unavailable result. Never send the request, start a server, open a browser or invent navigation on the default path. A developer service failure must leave the last known UI intact in the analysis.
