English | [简体中文](../zh-CN/react-native-model-cases.md) | [한국어](../ko/react-native-model-cases.md)

# React Native conversion and proof cases

[UI map](react-native-ui.md) · [Style inputs](react-native-styles.md) · [Conversion](react-native-model.md) · [Proof boundaries](react-native-model-proof.md) · [Cases](react-native-model-cases.md)

All cases are proposed and `unverified`. Keep declared input, resolved value, conversion, versioned model, layout, drawn parts and independent OS comparison separate. Pair recordings only after matching builds, assets, fonts, state, scale, direction and event order. Carry [the first screen checks](react-native-screen-cases.md) into each comparison.

<a id="rn115"></a>

## RN115 · Fill outside a rounded image

[`overlayColor`](https://reactnative.dev/docs/image-style-props) is Android-specific. Hold a small opaque local image over a contrasting background. Cross radius `0` and `12` with omission, transparent black, opaque red and a reset to null. The [manager](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageManager.kt#L181) handles null. Check [rounding parameters](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageView.kt#L442) before attributing a change to the overlay. Record no rounding parameters, transparent sentinel and active overlay separately.

Follow [`cornerFillColor`](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22711) through [paint order](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/box_paint.rs#L54), [device-scale inset](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/corner_fill.rs#L24) and [empty or square exit](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/corner_fill.rs#L46). Compare corner masks, antialiased boundary, center and outside at `1×` and `2×`. The [color cell](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L60814) lacks an official comparison. Keep iOS omission separate.

<a id="rn116"></a>

## RN116 · Tint versus image fit and repeat

Use a nonsquare image with transparent holes and multiple colors. Toggle tint and clear it while keeping fit fixed. Trace [the Android color filter](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageManager.kt#L243), [model tint](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22728) and [pixel adjustment](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/image_content.rs#L127). Inspect alpha and uncolored pixels. One [supported color example](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L38348) does not settle tint removal, template handling or the actual source decoder.

With tint unchanged, compare conflicting [`objectFit` and `resizeMode` inputs](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L303), then remove the higher-priority choice. Follow [Android tiling](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ImageResizeMode.kt#L69) for `repeat`. This key is missing from the [fit rule](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22716). Preserve repeated tile origin, scale and clip as a gap if confirmed. Substitution with `cover` would hide it.

<a id="rn117"></a>

## RN117 · Paragraph padding and baseline

For [`includeFontPadding`](https://reactnative.dev/docs/text-style-props), compare omitted, true, false, reset, fixed line height and fallback glyphs. Android [view default](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/ReactTextViewManager.kt#L425) and [paragraph default](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L115) both specify true. Verify the [effective paragraph key](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1250), [layout call](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1047) and [`fontExtentPadding`](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22899). Capture top, first baseline, last descent and height at two font scales.

Check [the shared metric requirement](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-layout/src/engine/text_rules.rs#L1307) even with a [positive matrix entry](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L39781). Missing glyph extents can block layout. Preserve the reason and the selected font. Check iOS text metrics independently without imposing Android padding.

<a id="rn118"></a>

## RN118 · Coupled elevation and light

On Android, compare [`elevation`](https://reactnative.dev/docs/view-style-props) at `0`, `1` and `6` with overlapping siblings. Move the same box within the window and toggle ancestor clipping. Record [pixel conversion and positive threshold](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L302), shadow extent, occlusion and hit order. Keep explicit stacking order separate.

[The rule](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L24020) writes a dp value and defaults `elevationLight` to `window`. [The length example](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L38120) has evidence. [The light example](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L38316) lacks an official comparison despite [light-specific code](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/light_shadow.rs#L34). The pair requires its own platform reference. Test a missing light separately from explicit zero elevation.

<a id="rn119"></a>

## RN119 · Grouped decoration and font weight

Start with [`underline line-through`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L1049). The [write](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22948) keeps the combined name. Compare the [single-line labels](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L7780) to the [two-line painter test](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/decoration.rs#L1033). Inspect both line positions, thickness, color, style, glyph intersections and clipping. Keep a missing exact matrix label distinct from a failed draw.

Compare numeric `700`, string `"700"` and `bold` in the [weight table](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22880). All can reach [the number class](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L6800). Check selected face, fallback and width separately. Try `semibold` as a missing-key control. Require the resolved platform fact before assigning any replacement weight.

<a id="rn120"></a>

## RN120 · Preserve loss at each boundary

For the [first switch](react-native-switch.md), follow the row's known flex inputs, visible text, colors, thumb, owner and action separately. Confirm [the receiver lookup](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/mod.rs#L224) and [rejection plan](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/declarations/rejected.rs#L55) on an absent direction, incompatible unit, malformed tuple and missing native measurement. Review [existing negative inputs](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/scripts/platforms/convert.test.mjs#L405) before writing any new fixture.

Missing source stays unknown. An unresolved winner needs its reason. A confirmed winner outside the vocabulary belongs in `unmodeledStyle`. Keep a lost state transition, accessibility action or intrinsic measurement in its own gap record. Mark confirmed drawing failures `unrenderable` with a reason. A missing independent comparison remains `unverified` even after a viewer produces pixels.
