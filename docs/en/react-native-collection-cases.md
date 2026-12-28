English | [简体中文](../zh-CN/react-native-collection-cases.md) | [한국어](../ko/react-native-collection-cases.md)

# React Native sections, virtual content and images

[Component paths](react-native-views.md#cases) · [Sections](#section) · [Layout](#rules) · [Visibility](#virtual) · [Spacers](#collection) · [Images](#image)

These are static predictions for `0.89.1`. At each transition compare item identity, measured geometry, visible content, accessible children and the settled frame. Keep unmounted data and missing source evidence separate. Device and viewer comparisons remain `unverified`.

<a id="section"></a>

## RN39 · Empty sections still have positions

Use sections `A` with keys `p` and `q` and `B` with no rows. [`SectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L245) supplies array access and defaults sticky section headers on for iOS and off for Android. [`VirtualizedSectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedSectionList.js#L187) adds two positions per section, so the flattened count is `6`. The [keys](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedSectionList.js#L277) in order are `A:header`, `A:p`, `A:q`, `A:footer`, `B:header` and `B:footer` with explicit section keys and item extraction. An absent renderer can leave the corresponding position empty.

Enable sticky headers explicitly. With no list header the indices are `[0,4]`. Add one list header and expect `[1,5]`. Insert an item in `A` and expect `[1,6]`. Compare a reordered section with explicit keys and index fallbacks. Trace the [nested list branch](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L1537) where a view replaces the default scroller. Recheck [viewability](react-native-event-cases.md#window) and focus after removal.

<a id="rules"></a>

## RN40 · Which width sets the percentage

[`experimental_LayoutConformance`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/LayoutConformance/LayoutConformance.js#L20) requires a mode and children. Its container uses `display=contents`. Put the same relative parent of measured width `200` with zero border and horizontal padding `20` per side inside each mode. Give an absolute child width `50%`, no margins and no min or max override. Confirm the parent establishes the containing block.

- [`compatibility`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/YogaLayoutableShadowNode.cpp#L590) enables `YGErrataAll`. If available inner width is `160`, [the absolute percentage calculation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/AbsoluteLayout.cpp#L471) uses `160` and gives `80`.
- [`strict`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/YogaLayoutableShadowNode.cpp#L576) omits that bit. With the stated border, measured width minus border gives `200` and the result is `100`. The [auto minimum flag](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L144) defaults to `false` and keeps a different [erratum](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/YGEnums.h#L70) active. Repeat with a shrinking text child for that flag. Inspect inherited mode before and after a nested override.


<a id="virtual"></a>

## RN41 · A hidden item retains a footprint

Check [the manager configuration](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L56) before using `unstable_VirtualView`. Only `VirtualView` present and `VirtualViewExperimental` absent selects the former. In the other combinations the wrapper chooses the latter. Record each lookup and the load outcome. Stop on unresolved registration.

Start with [ordinary visible content](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L163) of measured size `120 × 36`. Drive [`Hidden`, `Prerender` and `Visible`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L119) in that order. The hidden transition can remove children and compose [minimum width and height](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L77) from the target rectangle. Check a custom `hiddenStyle` returning `null`. Prerender schedules content in a transition. Visibility sets the content state directly. Compare [event mode, prior render state](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L103), [next children](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L145), focus and any lost local state. An event alone cannot confirm that the frame committed.

<a id="collection"></a>

## RN42 · Estimate the remaining row or column

1. Fix [window dimensions when the constants load](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/FlingConstants.js#L13) at `420 × 840`. Use stable keys and counts `6`, `7`, `8`, `9`. The [initial request](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/VirtualCollectionView.js#L97) is `7` items, capped by collection size. At `9` the remaining `2` use an initial estimated height of `240` for `unstable_VirtualColumn` or width of `120` for `unstable_VirtualRow`. Compare an in-place rotation with a fresh module load.
2. Use a positive overlap of `120` and measured step of `50`. The [column](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/column/VirtualColumnGenerator.js#L40) uses top and height. The [row](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/row/VirtualRowGenerator.js#L40) uses left and width. Each looks back at most `3` consecutive virtual siblings. The [request](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/VirtualCollectionView.js#L177) rounds `2.4` up to `3` and caps it at `2` remaining. Check that the [spacer disappears](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/VirtualCollectionView.js#L127).
3. Compare no previous sibling, zero measured step, right-to-left ordering and an unexpected target type. The [element check](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/row/VirtualRowGenerator.js#L34) can throw. Record invalid geometry and the actual error. Never replace an absent observation with a fabricated row.

<a id="image"></a>

## RN43 · Select a resource and keep the caption

Use only recorded assets. Pin the resource digest, dimensions, density, crop, load state and event order. Compare candidate selection with decoded output separately.

| Change | Source prediction | Check |
| --- | --- | --- |
| [Set `source`, `src` and `srcSet`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageSourceUtils.js#L49) | With only a `2x` entry the `src` value joins at `1x`. An explicit `1x` suppresses that addition. | Remove `srcSet` and then `src`. Check resulting order, unknown density and unavailable local bytes. |
| One array entry with dimensions | [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L201) seeds size from the sole entry. [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.ios.js#L164) uses base and caller styles in this array branch. | Compare single object, array, explicit style and intrinsic measurement. Empty `srcSet` with no `src` can leave an empty array and an invalid first-element read on Android. |
| [`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageBackground.js#L84) | Parent style sizes the outer view. Width and height are forwarded to the image before `imageStyle`. Children follow the image. | Give the parent width `180` and inner image width `120`. Compare the caption, crop, clip and hit target during failure and recovery. |
