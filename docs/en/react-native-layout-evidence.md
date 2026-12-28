English | [简体中文](../zh-CN/react-native-layout-evidence.md) | [한국어](../ko/react-native-layout-evidence.md)

# What the React Native layout records show

[UI map](react-native-ui.md) · [Counts](#counts) · [Input to model](#model) · [Pixels](#pixels) · [Recheck](#repeat) · [Next comparisons](react-native-layout-cases.md)

The stored [Yoga](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/yoga-viewports.json) and [GPUI](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/gpui.json) files agree within `0.001` logical points at every one of 2,192 coordinates. They start from resolved `View` trees. This comparison leaves app execution, dynamic state, native text, screen density, platform paint and end-to-end viewer parity `unverified`.

<a id="counts"></a>

## Match only records with a counterpart

| Logical viewport | Full trees | Omissions | Yoga boxes | GPUI boxes | Different coordinates | Outside tolerance |
| --- | --- | --- | --- | --- | --- | --- |
| 192 × 120 | 20 | 20 | 128 | — | — | — |
| 255 × 173 | 20 | 20 | 128 | — | — | — |
| 390 × 844 | 24 | 44 | 274 | 274 | 66 | 0 |
| 1440 × 920 | 24 | 44 | 274 | 274 | 17 | 0 |

- [Tree ledger](../evidence/react-native/0.89.1/layout/trees.tsv). Of 136 paired trees, 29 contain a nonzero decimal difference. This affects 73 of 548 boxes and 83 coordinates. The largest absolute difference in the serialized numbers is `0.0000610351564` at `grow-1440`, box `2`, width. Yoga gives `934.3333129882812` and GPUI `934.3333740234376`. The driver [uses floating point and an inclusive tolerance](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga/replay.rs#L8). The decimal comparison here reads the saved digits directly.
- [One-key controls](../evidence/react-native/0.89.1/layout/controls.tsv). Both large widths together have 88 independent omissions. Each changes geometry. The two records identify the same 306 changed coordinate positions across 204 boxes relative to their own full trees. The smallest per-control maximum change is `5.5`. The [small Yoga file](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/yoga.json) independently has 40 effective omissions with 89 changed positions across 69 boxes. A missing GPUI file stays blank.
- Index boxes from `0` in preorder. `2.w` means the third box's width. In `controls` a signed delta is the omission minus its full value. The Yoga peak selects the first largest absolute change, and the two GPUI values use that same coordinate. `gpuiMaxDelta` is the independent absolute maximum. A changed position exceeds `0.001`.

<a id="model"></a>

## Follow an input to the model

[The original fixtures](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json) supply 20 cases. [The viewport set](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/viewports.json) adds 4 and keeps `zero-shrink`, `negative-flex`, `wrap`, `wrap-center` and `minimum` inside a `192 × 120` container. For these 5 cases the extra outer view changes preorder numbering. A pointer in the control ledger is relative to the fixture before wrapping. Preserve this constraint when interpreting results at desktop width.

[Inputs](../evidence/react-native/0.89.1/layout/inputs.tsv) contain 42 distinct `ViewStyle` paths shared by [SDK and registry](react-native-styles.md#gaps). Across the viewport fixtures 41 have at least one omission. `flex`, `flexBasis` and `flexShrink` each occur in two removal locations, bringing the total to 44 per width. The [host](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/measure.mm#L47) skips `backgroundColor`. The small set removes 17 distinct names. Count paths, measurement combinations and property candidates separately.


Only [the full RTL example](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390.json) and its [start](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginStart.json) and [top](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginTop.json) controls retain v1 models. [Ordered declarations](../evidence/react-native/0.89.1/layout/writes.tsv) cover 21 nodes, 403 writes and 24 property names. Of these writes 189 come from `View` defaults and 214 from 19 input paths. There are 88 earlier writes to a property repeated in the same node. `lastInNode` records array position only. Confirm effective layout against geometry. The [synthetic source range](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga.rs#L248) covers all 46,777 bytes of the expanded input, so it cannot identify an original JSX span.

<a id="pixels"></a>

## RN44 · One margin, two independent checks

On the first teal child in [the RTL fixture](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/viewports.json#L5), `marginStart` follows `3 → 16 → 44` and `marginTop` follows `3 → 18 → 32` in the full retained model. Remove just one declaration each time. Look for the fallback value and the corresponding change in the original image. The pixel count covers changes to all colors in the entire image.

| Width | Saved GPUI image | Child x, y, w, h rounded | Pixels changed |
| --- | --- | --- | --- |
| 390 | [Full](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390.png) | 48, 80, 234, 247.04 | — |
| 390 | [− `marginStart`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginStart.png) | 48, 80, 262, 247.04 | 14,226 |
| 390 | [− `marginTop`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginTop.png) | 48, 66, 234, 247.04 | 21,532 |
| 1440 | [Full](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-1440.png) | 48, 80, 1284, 271.36 | — |
| 1440 | [− `marginStart`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-1440-without-marginStart.png) | 48, 80, 1312, 271.36 | 15,714 |
| 1440 | [− `marginTop`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-1440-without-marginTop.png) | 48, 66, 1284, 271.36 | 118,436 |

[Pixel bounds](../evidence/react-native/0.89.1/layout/pixels.tsv) use the 7 distinct opaque colors on each of 6 PNGs, 4,961,880 pixels in total. The left and top edges use the first occupied pixel. Right and bottom use the first coordinate beyond the last occupied pixel. The largest absolute difference from the corresponding GPUI logical edge was below `0.4` at this scale. Overlap can hide a color's true extent. This check applies only to the visible extrema of these solid rectangles. Yoga has no reference pixels.


<a id="repeat"></a>

## Recheck the stored files without running the app

1. Match the [21 file digests](../evidence/react-native/0.89.1/layout/files.tsv) at the [original change](https://github.com/de-novo/dui/commit/5c8189596309da6fb143dc168521ca111d908bd8) and [review base](https://github.com/de-novo/dui/commit/276b5f5fdc7fc89ec589807db3dc2df2c50610e2). All match. Verify the [expanded input](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/resolved-views.json) digest against the three model documents. Check every full and omitted tree against the [size and wrapper rules](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga.rs#L29) and the single removed JSON pointer.
2. Match tree keys and preorder counts before comparing absolute x, y, width and height. The [measurement](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/measure.mm#L85) sets `YGErrataAll` and point scale `0`. Compare [the default Fabric setting](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/YogaLayoutableShadowNode.cpp#L677), [Yoga configuration](https://www.yogalayout.dev/docs/getting-started/configuring-yoga) and [device rounding](https://reactnative.dev/docs/pixelratio) separately. A later [mode override](react-native-collection-cases.md#rules) changes the experiment.
3. Decode the retained images to RGBA and compare color counts and changed pixels twice. This audit used ImageMagick and FFmpeg. The [original report](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/README.md) describes 136 matching reversed PNGs and a local converter regression experiment. The full pairs and that run's logs are absent from this directory. The [workspace test](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/tests/react_native_yoga.rs#L10) reads only the 3 small-width RTL documents. This audit read files only. It did not rerun the [host or painter](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/README.md), reverse pass or product tests.
