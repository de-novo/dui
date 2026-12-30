English | [简体中文](../zh-CN/flutter-scroll.md) | [한국어](../ko/flutter-scroll.md)

# Flutter scrolling and sliver geometry

Use the [layout baseline](flutter-layout.md) with [W24–W31](flutter-widget-scenarios.md). A sliver reports separate extents for advancing the scroll position, placing the next child, painting, hit testing and caching. The same initial screenshot can conceal differences in all of them. The following expectations derive from source. Runtime results remain unverified.

## A discriminating case

For [`SliverFillRemaining`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_fill.dart#L272) the defaults are `hasScrollBody = true` and `fillOverscroll = false`. On a vertical viewport use a fixed, non-pinned leading sliver with scroll extent 200, a scrollable child and no overlap. The viewport is 600 logical units. Compare the following at rest and after scrolling 100.

| ID | Scroll | Preceding | Leading layout | Remaining paint | Flutter child extent | DUI fixed input |
| --- | --- | --- | --- | --- | --- | --- |
| G11 | 0 | 200 | 200 | 400 | 400 | 400 <a id="case-g11"></a> |
| G12 | 100 | 200 | 100 | 500 | 500 | 400 <a id="case-g12"></a> |

- [Viewport sequencing](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L810) advances preceding scroll and layout independently. The [scrollable branch](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L126) takes remaining paint and compensates for negative overlap. With a positive extent and no overlap, that is the tight main-axis offer to the child. An offscreen child with zero extent and positive cache has another branch.
- The [rule](../../rules/input/native-surroundings.v1.json) names `viewportMainAxisExtent` and `precedingScrollExtent`. The [proof adapter](../../crates/dui-native-map/examples/bridge/around/scroll/viewport.rs) passes them to the [Rust calculation](../../crates/dui-native-map/src/placement/viewport/slivers.rs). Its scrollable result uses `max(0, viewport − before)`. G12 changes the remaining paint without changing either input.
- This identifies a source-level information gap. Check the emitted facts, winning model declaration and final shared bounds before calling it an observed product difference. With `hasScrollBody = false`, compare [intrinsic child size](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L191) with the remainder and separately test the [overscroll branch](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L262). The modeled minimum leaves the child's own sizing relevant.

## Sliver contract

All 12 [constraint inputs](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L197) are required. Check [normalization](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L467) and [debug validation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L508). Exclude NaN. A signed overlap is distinct from an out-of-range scroll offset.

| `SliverConstraints` | Meaning and condition |
| --- | --- |
| `axisDirection`, `crossAxisDirection` | Axes must be perpendicular. Record both signs. |
| `growthDirection`, `userScrollDirection` | Track the sequence direction apart from user movement. |
| `scrollOffset`, `precedingScrollExtent` | Nonnegative local offset and total scroll extent of previous slivers. |
| `overlap`, `remainingPaintExtent` | Signed overlap and nonnegative remaining paint budget. |
| `crossAxisExtent`, `viewportMainAxisExtent` | Nonnegative cross-axis offer and full main-axis viewport. |
| `remainingCacheExtent`, `cacheOrigin` | Nonnegative cache budget with zero or negative origin. |

The 12 [geometry inputs](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L646) are optional. Check both the [local conditions](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L864) and the [relationship to the incoming budget](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1411).

| `SliverGeometry` | Meaning and condition |
| --- | --- |
| `scrollExtent`, `maxPaintExtent`, `maxScrollObstructionExtent` | Default 0. Separate total scroll contribution, maximum painting and fixed obstruction. |
| `paintOrigin`, `paintExtent` | Both start at 0. Extent is nonnegative, subject to maximum paint with precision tolerance. Origin plus extent must fit remaining paint. |
| `layoutExtent`, `hitTestExtent` | Each falls back to paint extent. Both are nonnegative. Layout cannot exceed paint. |
| `cacheExtent` | Use the supplied nonnegative value, else effective layout extent. |
| `visible`, `hasVisualOverflow` | Visibility defaults to positive paint extent. Overflow defaults to false. Neither measures occlusion by another layer. |
| `crossAxisExtent`, `scrollOffsetCorrection` | Both can be absent. A supplied correction cannot equal 0. Retain the correction pass before trusting the final offset. |

## Viewport and delegate branches

| Type | Values |
| --- | --- |
| `painting.AxisDirection` | `up`, `right`, `down`, `left` |
| `rendering.GrowthDirection` | `forward`, `reverse` |
| `rendering.ScrollDirection` | `idle`, `forward`, `reverse` |
| `rendering.SliverPaintOrder` | `firstIsTop`, `lastIsTop` |
| `widgets.ScrollViewKeyboardDismissBehavior` | `manual`, `onDrag` |

1. [`ScrollView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L129) starts vertical, forward and without shrink wrapping. An explicit primary scroll view cannot take an explicit controller. Shrink wrapping excludes a center key. The anchor must be in `[0, 1]`. A supplied semantic child count must be nonnegative. Preserve the actual [controller](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L72) and each [position](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L189), including any restored offset.
2. [`Viewport`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/viewport.dart#L56) needs an offset, defaults to `down`, anchor 0, `firstIsTop` and `Clip.hardEdge`. Distinguish [absolute cache distance from viewport multiples](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L42). Check the effective [default of 250](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L289) and any legacy cache arguments. The cache budget does not establish the precise number of built children.
3. For [`ListView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1307) choose at most one of `itemExtent`, `itemExtentBuilder` and `prototypeItem` on constructors accepting them. With none, inspect actual child measurements and estimation. [Explicit lists and builders](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L353) can add keep-alive wrappers, repaint boundaries and semantic indices. The default list enables all 3. A wrapped, cached or retained item need not be visible.
4. [`ListView.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1567) uses item and separator builders. `findItemIndexCallback` counts items. The deprecated `findChildIndexCallback` counts children including separators. They are mutually exclusive. Verify key-to-index lookup after reorder and distinguish both index spaces from semantic indices.
5. [Fixed grid count](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L392) and [maximum tile extent](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L502) are separate policies. Require positive count or maximum, positive child aspect ratio, nonnegative gaps and nonnegative explicit main extent. Remove inter-item spacing from usable cross extent. An explicit main extent overrides the ratio for tile sizing.

## Boundary checks

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| G13 | Fixed item extent 40, offset 80, viewport 100, no padding or separators. | With enough items, indices 2 and 3 are fully visible and 4 has 20 visible units. Compare nearby offsets on both sides of 80 and record actual cached indices. <a id="case-g13"></a> |
| G14 | Separated count 0, 1 and 4. Move logical item 2 to the start. | Expect 0, 1 and 7 delegate slots. Before moving, item 2 uses child slot 4. The default semantic count stays 4 for the last list. <a id="case-g14"></a> |
| G15 | Grid width 320, count 3, cross gap 10, ratio 2, main gap 8. Then set main extent 60. | Tile width 100, height 50, row stride 58. With explicit height the stride becomes 68. Reverse cross-axis order without changing tile dimensions. <a id="case-g15"></a> |
| G16 | Maximum extent 100 with gap 10. Try cross extent 219, 220 and 221. | Pinned count uses the ceiling of extent divided by 110, at least 1. Expect 2, 2 and 3. At 220 calculate the actual 105 tile width and compare with the nominal maximum. <a id="case-g16"></a> |
| G17 | `SliverFillViewport` with viewport 400 and fraction 0.75. Toggle end padding. | Item length 300. With padding expect 50 at each end, otherwise 0. Check fractional pages and [restoration](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L119). <a id="case-g17"></a> |
| G18 | Header minimum 56, maximum 152, local offsets 0, 48 and 120, no stretch or snap. | Compare the simple shrinking heights 152, 104 and 56 with [actual header geometry](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L386). Repeat pinned and floating. Track obstruction separately. <a id="case-g18"></a> |
| G19 | Vary geometry with paint 40, layout 41, then with correction 0. Introduce a valid nonzero correction separately. | Check each debug failure. For a real correction, verify [early return and a new layout pass](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L843) before accepting the result. <a id="case-g19"></a> |
| G20 | Start at offset 0, scroll to 100, destroy and recreate with the same storage key, then change key. | Record [saved position](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L97), keep policy, attachment and clamping. Repeat with no saved state and a different initial offset. <a id="case-g20"></a> |

G16 deliberately preserves conflicting evidence. The [API description](https://api.flutter.dev/flutter/rendering/SliverGridDelegateWithMaxCrossAxisExtent/maxCrossAxisExtent.html) states an upper bound. The [pinned calculation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L502) with a nonzero gap gives a counterexample. Record both, capture the actual host tile and avoid clamping the comparison to fit the description.

For each pass preserve the source widget, delegate, axis, position, child keys, actual built range, visible region and timing. Compare [fixed and varying extents](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fixed_extent_list.dart#L68) with [measured-child lists](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_list.dart#L40). The [official sliver guide](https://docs.flutter.dev/ui/layout/scrolling/slivers) describes composition. Any unobserved child, platform physics, correction or intermediate frame stays unconfirmed.
