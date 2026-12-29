English | [简体中文](../zh-CN/react-native-value-cases.md) | [한국어](../ko/react-native-value-cases.md)

# React Native omission and boundary scenarios

[Value index](react-native-values.md#domains) · [Observation rules](react-native-ui.md#layers) · [Earlier scenarios](react-native-prop-cases.md)

Each expected branch below comes from `0.89.1` source. Start with the same device configuration and stable data. Vary one input, capture before and after, restore it and compare with a cold start. Record actual callbacks, native props, mounted geometry, semantics and pixels independently on iOS and Android. None were collected here.

<a id="modal"></a>

## RN11 · Open and dismiss a sheet

1. Start with `visible` omitted, then `undefined`, `null` and `false` in separate cold starts. The [class default](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L238) is `true`. The initial render flag tests strict equality with `true`. Expect a host candidate for omission and `undefined` under class defaulting. Explicit `null` and `false` fail that test. The [native spec](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/modal/specs/RCTModalHostViewNativeComponent.js#L108) names `false`. A skipped host never receives a value.
2. With `presentationStyle` absent, change `transparent` from `false` to `true`. The [wrapper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L292) moves from `fullScreen` to `overFullScreen` and bypasses `backdropColor`. Check the underlying screen and focus separately. Keep an incompatible explicit presentation and a missing `onRequestClose` with swipe dismissal as [development diagnostics](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L195).
3. Request closing once with the parent retaining `true` and once with the parent committing `false`. [Visibility](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L275) on iOS also reads `isRendered` until [dismissal](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L315) clears it. Android uses the prop alone at this check. Compare the request, parent update, host removal, final disappearance and focus return. Keep an interrupted reopen separate.

<a id="press"></a>

## RN12 · Hold, move and release

[Pressable](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L289) passes `unstable_pressDelay` as `delayPressIn`. Start stationary with an enabled target and both callbacks. Count from responder grant. For finite inputs the [timer](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L462) adds the nonnegative activation delay to the [normalized](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L928) long delay. Its minimum is `10` ms. The missing long delay uses `500` ms minus the activation delay before applying that minimum.

| Activation (ms) | `delayLongPress` (ms) | Scheduled from grant (ms) |
| --- | --- | --- |
| 0 | — | 500 |
| 100 | — | 500 |
| 100 | 500 | 600 |
| 100 | 0 | 110 |
| 600 | — | 610 |

Test one tick before and after each timer and both event orders at equality. The [movement check](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L502) uses a strict distance comparison. With the [initial limit](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L266), compare `10` and `11` while inside the press rectangle. Repeat outside it. A recognized long press with a handler can suppress [release activation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L755). [Press-out delay](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L783) also considers a default minimum press duration of `130` ms. Check the pressed style, callback order and release independently. Timer targets alone cannot prove dispatch.

<a id="list"></a>

## RN13 · Insert a row and approach the end

- The [FlatList note](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L125) and [SectionList note](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L89) describe a key and index fallback. The [shared extractor](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizeUtils.js#L246) reads a non-nullish object `key`, then `id`, then the string index. Compare an ID-only row, a row without either field and a row with both. Prepend one item. Record the extractor result, mounted row identity, selection and local edit separately. A [multi-column row](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L556) joins the cell keys. Regrouping can change that row key.
- Fix visible length at `400`. With `onEndReachedThreshold` omitted, a [helper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedListProps.js#L325) supplies `2`. With virtualization disabled, [render ahead](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L815) tests distance strictly below `800`. The [priority calculation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L114) halves the product to `400` and uses other conditions too. Neither decides callback delivery.
- For the [callback](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L1816), first supply valid metrics, no pending scroll update, a handler and the last cell in the window. On fresh runs omission accepts `2` distance units but rejects `3`. Explicit `2` accepts `800` but rejects `801`. Log content length, the [near-zero adjustment](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L1838), suppression on a repeated visit and reset after leaving. Repeat at the start with the first cell and `onStartReachedThreshold`.

<a id="sticky"></a>

## RN14 · Stick a header and pull to refresh

1. Keep the [FlatList flag](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L162) in the evidence. With clipping omitted the helper yields `true` on Android. On iOS the flag chooses the default. Test explicit `false` and `true` too. Add a nonempty `stickyHeaderIndices`. The [Android content container](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1867) then receives `false` for clipping even if the list requested `true`. The [outer scroll view](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1937) gets `scrollEventThrottle` of `1` with sticky headers. Count mounted, attached, visible and occluded rows separately.
2. Add a [refresh control](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1973). It sits inside the iOS scroll view. On Android it wraps the scroll view and takes outer layout styles. Despite `NP0343`, the inner Android branch defaults `nestedScrollEnabled` to `true` here. Explicit `false` survives. Record the drag recipient, indicator owner, child offset and controlled completion.

<a id="keyboard"></a>

## RN15 · Edit a field and submit

- For `NP0429` compare omission and `none`. The [Android wrapper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L609) selects `sentences` on omission and passes it to the [host](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L657). The [native annotation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/AndroidTextInputNativeComponent.js#L274) names `none`. Keep keyboard language and type fixed. A requested capitalization mode cannot establish the typed result.
- [Resolve](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L923) `readOnly=false` against `editable=false`. The former selects editability. `inputMode=none` selects a [default keyboard type](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L698) and requests no soft keyboard on focus. Vary `enterKeyHint` against `returnKeyType`. Capture focus, selection, software keyboard and entered text independently. Android rejects a non-nullish `value` with a positive child count.
- For [submission](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L447), try omission, `newline`, `submit` and `blurAndSubmit`. The first two resolve to `blurAndSubmit` on one line and `newline` on multiple lines. The other two pass through. Compare the newline in the value, submission count, blur and focus after a parent rejects or accepts the edit.

<a id="spin"></a>

## RN16 · Stop and restart a progress indicator

With `color` omitted, [bindings](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L113) select [`#999999`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L28) on iOS and `null` on Android. Explicit `null` bypasses the iOS binding default. Check the actual color in light and dark appearance. Compare `small` and `large` at [`20` and `36`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L181) per side, then a numeric Android size of `24`. Keep zero and negative sizes as boundary probes. The [outer view](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L156) has separate styles. Toggle `animating` and the iOS `hidesWhenStopped`. Compare outer bounds, internal drawing, motion and accessibility after stopping and restarting.
