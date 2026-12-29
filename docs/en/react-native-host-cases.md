English | [简体中文](../zh-CN/react-native-host-cases.md) | [한국어](../ko/react-native-host-cases.md)

# React Native host checks and counterexamples

[UI map](react-native-ui.md) · [Build pairing](react-native-builds.md#join) · [Execution limits](react-native-host.md#limits) · [Inputs](#inputs) · [Cases](#cases)

<a id="inputs"></a>

## What the upstream tests actually reference

Inspect the [`0.89.1` revision](https://github.com/react/react-native/tree/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native) directly. The [package archive](react-native-entry.md#inputs) alone does not supply these test files. In the tables `rn/` denotes `packages/react-native/` at that commit. There are `189` paths ending in `-itest.js`, including `20` ending in `-benchmark-itest.js`. Parse syntax only. No assertions ran.

| Index | What is counted | How to check it |
| --- | --- | --- |
| [Components](../evidence/react-native/0.89.1/host/components.tsv) | `32` entries. `19` public only, `2` both, `2` internal only, `9` neither. | Follow `case` to the [component cases](react-native-views.md#cases). Internal paths for `View`, `Text`, `SafeAreaView` and `unstable_VirtualView` stay separate. |
| [JSX sites](../evidence/react-native/0.89.1/host/tags.tsv) | `117` entry and file pairs in `77` files, `1824` opening tags. Includes `11` benchmark pairs in `10` files, `62` tags. | `106` named value imports and `2` direct `require` member bindings from `react-native` give `1793` tags in `71` files across `21` entries. `9` internal pairs contribute `31` tags. Keep repeated lines for adjacent tags. |
| [Observation sites](../evidence/react-native/0.89.1/host/observations.tsv) | `294` file and spelling pairs, `25` spellings, `3580` distinct file, spelling and line combinations. | Within those files count literal `Fantom` and `NativeFantom` methods and selected `*.` suffixes. `coLocated` indicates file membership only. A call can target a different object. |

Resolve file-local value aliases such as `experimental_LayoutConformance` to `LayoutConformance`. Keep the internal import path. This lexical pass cannot resolve arbitrary wrappers, conditional bindings, shadowing, execution order or dynamic components. For instance, [a benchmark](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/__tests__/View-vs-ViewNativeComponent-benchmark-itest.js#L34) iterates component values and [a list benchmark](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/__tests__/VirtualizedList-stickyHeaders-benchmark-itest.js#L77) exercises a static method. Missing tags cannot establish absent tests.

<a id="cases"></a>

## Proposed checks and rejection conditions

Each case is `unverified`. Save the supplied state, target, surface, action, observation time and independent reference separately. Never infer a device result from an upstream assertion.


<a id="rn50"></a>

### RN50 · Discovery, recording and state identity

For a known registered route with a parameter, inspect the [source-only archive](react-native-host.md#dui) first. Match `sourceSnapshot`, `screenId`, `runtime`, `observedPath`, logical `width` and local PNG. Check decoded dimensions separately. Reject a stale snapshot, unknown ID, ambiguous declaration, path outside the recording directory or invalid image. A valid import still needs content and state review.

[Duplicate identity](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_capture.rs#L140) uses `screenId`, `runtime` and `width`. Two captures at the same tuple in one manifest collide even if values or paths differ. Keep separate imports against the same original run. Preserve state, action and theme labels externally. The [state constructor](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_capture.rs#L186) supplies `observedPath` and runtime, without switch value or theme. Do not fake a different width or overwrite the earlier observation.

<a id="rn51"></a>

### RN51 · Geometry and text scale

Start with the [fixed parent and percentage child](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/__tests__/View-itest.js#L35). Inspect `100 × 100` and `20 × 50` logical boxes, parent and absolute coordinates, flattening and mount changes. Repeat with a fresh root at width `320`, then vary font scale from `1` to `1.5` with wrapped text. Check root disposal restores global dimensions. Verify that enabling metrics changes evidence availability without changing layout. Reject a glyph, baseline or line-count pass based solely on the stub.

<a id="rn52"></a>

### RN52 · Controlled change and rollback

Use the [switch event](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/__tests__/Switch-itest.js#L90) with `value=false` and a supplied `true`. Separate callback counts, payload, owner acceptance, committed prop, native command and observed thumb position. Compare accepting, declining and disabled states. A manually dispatched event can bypass real hit testing. Independently check the disabled control on each OS.

<a id="rn53"></a>

### RN53 · Platform and resource controls

The [indicator test](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/__tests__/ActivityIndicator-itest.js#L27) checks Android default, large and numeric extents of `20`, `36` and `42`. [`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/__tests__/InputAccessoryView-itest.js#L18) expects no Android output. Neither result settles the iOS branch. Compare [a registered `100 × 100` image](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/__tests__/Image-itest.js#L1047), an error and an unregistered URI. Verify event order and the actual decoded asset separately. No remote fetch is needed.

<a id="rn54"></a>

### RN54 · Scroll, time and stale results

Take a stable item key, [scroll](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/__tests__/ScrollView-maintainVisibleContentPosition-itest.js#L80), prepend a row and retain the key and offset trace. Queue [a native event](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/__tests__/ScrollView-itest.js#L184) before settling. Compare before dispatch, after the work loop and after a fixed frame budget. Repeat with identical inputs. Change the selection before an old result arrives, then cancel or time out. Require the newer selection and its static fallback to survive. Keep momentum, clipping, accessibility focus and display timing unverified without platform evidence.
