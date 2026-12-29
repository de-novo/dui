English | [简体中文](../zh-CN/flutter-paint.md) | [한국어](../ko/flutter-paint.md)

# Flutter paint, pictures and resources

[Check the miter limit](flutter-accessors.md) before reading the table. The default stroke limit and the value returned by the getter differ in this SDK revision.

[Pinned SDK](flutter-audit.md) and [DUI baseline](https://github.com/de-novo/dui/tree/2533adf13b631aad0ce9aeac82ed48e347987050) for [W45–W48 and W53](flutter-widget-scenarios.md). P01–P20 are proposed comparisons. No painter, program or device ran.

## From widgets to calls

[CustomPaint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L847) requests `Size.zero` without a child, subject to constraints. `isComplex` and `willChange` both default to false and advise caching. [RenderCustomPaint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L636) orders painter, child and foreground painter. Save the offset, size, clip, transforms and a snapshot of every mutable argument at call time. Record the parent layer and content boundary.

[Painter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L206) repaint notifications may skip build and layout. `shouldRepaint` compares delegates. A size change can trigger paint independently. Check the [semantics delegate](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L244) and [hit tests](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L557) separately. A null hit result defaults to a hit for the background and a miss for the foreground.

[Canvas](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6877) has 39 declared public methods, excluding its factory and inherited members. Compare the exact `Flutter/dart:ui.Canvas.` suffix in the [drawing rules](../../rules/input/drawing.v1.json). The 26 matches below group by operation.

| Operation | SDK |
| --- | --- |
| `save` | `save` |
| `saveLayer` | `saveLayer` |
| `restore` | `restore` |
| `translate` | `translate` |
| `scale` | `scale` |
| `rotate` | `rotate` |
| `skew` | `skew` |
| `concat` | `transform` |
| `clipRect` | `clipRect` |
| `clipPath` | `clipRRect`, `clipRSuperellipse`, `clipPath` |
| `color` | `drawColor`, `drawPaint` |
| `line` | `drawLine` |
| `rect` | `drawRect` |
| `roundRect` | `drawRRect` |
| `path` | `drawRSuperellipse`, `drawPath` |
| `oval` | `drawOval` |
| `circle` | `drawCircle` |
| `arc` | `drawArc` |
| `image` | `drawImage`, `drawImageRect` |
| `points` | `drawPoints` |
| `vertices` | `drawVertices` |

## The other 13 methods

| SDK | Disposition |
| --- | --- |
| `getSaveCount`, `getTransform`, `getLocalClipBounds`, `getDestinationClipBounds` | Read the current stack, matrix and conservative bounds. Keep dependencies when readback selects later calls. |
| `restoreToCount` | State mutation. Requires the actual pre-call depth and target, including layer boundaries. |
| `drawDRRect` | Keep the nested round rectangles and hole with their radii. Test fill rule and stroke separately. |
| `drawImageNine` | Requires the source pixel center, destination rectangle and stretch regions. |
| `drawPicture`, `drawParagraph` | Require nested picture evidence or laid out text runs with font and offset. |
| `drawRawPoints` | A packed list is a candidate for points after validating pairs. Preserve mode, cap and hairline. |
| `drawAtlas`, `drawRawAtlas` | Preserve ordered sprite rectangles, transforms, colors, inner blend, paint and culling. |
| `drawShadow` | Keep path, elevation, occluder opacity, scale and light assumptions. Require a platform comparison. |

## 12 further drawing paths

| Operation | SDK |
| --- | --- |
| `clipPath` | `rendering.ClipPathLayer.clipPath`, `rendering.ClipRRectLayer.clipRRect`, `rendering.ClipRSuperellipseLayer.clipRSuperellipse`, `rendering.ClipRectLayer.clipRect` |
| `foreground` | `rendering.RenderCustomPaint.foregroundPainter`, `rendering.RenderEditable.foregroundPainter`, `widgets.CustomPaint.foregroundPainter` |
| `background` | `rendering.RenderEditable.painter` |
| `contentMask` | `rendering.RenderShaderMask.shaderCallback`, `rendering.ShaderMaskLayer.shader`, `widgets.ShaderMask.shaderCallback` |
| `calls` | `widgets.SnapshotWidget.painter` |

Only `rendering.RenderShaderMask.shaderCallback` and `widgets.ShaderMask.shaderCallback` also occur in the [native receiver inventory](flutter-declarations.md). Neither `widgets.CustomPaint.painter` nor `rendering.RenderCustomPaint.painter` has its own key here. The [call converter](../../crates/dui-native-map/src/drawing/calls/mod.rs) takes recorded calls. Prove each producer independently before counting a path as observed.

[PictureRecorder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8612) finishes a recording. The declared public methods on [Picture](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8444) are `toImage`, `toImageSync` and `dispose`. They expose rasterization and lifetime, with no public replay iterator over original calls. An offscreen raster may check pixels. It cannot recover paths, input names, event targets or ownership.

## Paint and color domains


[Paint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1288) has 14 getter and setter pairs, 2 constructors and `toString`. Read `Paint.from` from its source object at copy time. For a fresh instance, compare these initial values with the exact `dart:ui.Paint` receiver destinations. `context` is a rule disposition. A dash marks an absent path.

| SDK | Initial | DUI |
| --- | --- | --- |
| `isAntiAlias` | `true` | `edgeRendering` |
| `color` | `0xFF000000` | `context` |
| `blendMode` | `srcOver` | `blendMode` |
| `style` | `fill` | `context` |
| `strokeWidth` | `0.0` | `strokeWidth` |
| `strokeCap` | `butt` | `strokeLineCap` |
| `strokeJoin` | `miter` | `strokeLineJoin` |
| `strokeMiterLimit` | [Stroke `4.0`, getter `0.0`](flutter-accessors.md) | `strokeMiterlimit` |
| `maskFilter` | `null` | — |
| `filterQuality` | `none` | `imageSampling` |
| `shader` | `null` | — |
| `colorFilter` | `null` | `filter` |
| `imageFilter` | `null` | `filter` |
| `invertColors` | `false` | `filter` |

| Type | Values |
| --- | --- |
| `dart:ui.PaintingStyle` | `fill`, `stroke` |
| `dart:ui.StrokeCap` | `butt`, `round`, `square` |
| `dart:ui.StrokeJoin` | `miter`, `round`, `bevel` |
| `dart:ui.BlurStyle` | `normal`, `solid`, `outer`, `inner` |
| `dart:ui.FilterQuality` | `none`, `low`, `medium`, `high` |
| `dart:ui.TileMode` | `clamp`, `repeated`, `mirror`, `decal` |
| `dart:ui.ColorSpace` | `sRGB`, `extendedSRGB`, `displayP3` |
| `dart:ui.ImageByteFormat` | `rawRgba`, `rawStraightRgba`, `rawUnmodified`, `rawExtendedRgba128`, `png` |
| `dart:ui.Clip` | `none`, `hardEdge`, `antiAlias`, `antiAliasWithSaveLayer` |
| `dart:ui.ClipOp` | `difference`, `intersect` |
| `dart:ui.PathFillType` | `nonZero`, `evenOdd` |
| `dart:ui.PathOperation` | `difference`, `intersect`, `union`, `xor`, `reverseDifference` |
| `dart:ui.PointMode` | `points`, `lines`, `polygon` |
| `dart:ui.VertexMode` | `triangles`, `triangleStrip`, `triangleFan` |
| `painting.BoxShape` | `rectangle`, `circle` |
| `painting.BorderStyle` | `none`, `solid` |
| `painting.ImageRepeat` | `repeat`, `repeatX`, `repeatY`, `noRepeat` |
| `painting.BoxFit` | `fill`, `contain`, `cover`, `fitWidth`, `fitHeight`, `none`, `scaleDown` |

[Color](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L132) takes the low 32 bits as ARGB. `fromARGB` masks every integer to 8 bits. `fromRGBO` masks RGB and keeps the supplied floating opacity. `from` stores doubles, normally with alpha in [0, 1] and `sRGB` by default. `extendedSRGB` can exceed that interval in RGB. Preserve original components, space and premultiplication. [Packing](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L221) rounds each channel times 255 and clamps to [0, 255]. It loses precision and the space tag.

The [mode lookup](../../rules/input/flutter-blends.v1.json) has exactly the 29 [SDK values](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L582). [Layer defaults](../../crates/dui-native-map/src/flutter/defaults.rs) consult it. The table lists changed spellings, followed by unchanged ones. Check the blend stage, source, destination and coverage before using [DrawBlend](../../crates/dui-core/src/source_model/drawing.rs), whose vocabulary differs.

| SDK | DUI |
| --- | --- |
| `srcOver` | `normal` |
| `src` | `source` |
| `dst` | `destination` |
| `srcIn` | `source-in` |
| `dstIn` | `destination-in` |
| `srcOut` | `source-out` |
| `dstOut` | `destination-out` |
| `srcATop` | `source-atop` |
| `dstATop` | `destination-atop` |
| `dstOver` | `destination-over` |
| `colorDodge` | `color-dodge` |
| `colorBurn` | `color-burn` |
| `hardLight` | `hard-light` |
| `softLight` | `soft-light` |
| `clear`, `xor`, `plus`, `modulate`, `screen`, `overlay`, `darken`, `lighten`, `difference`, `exclusion`, `multiply`, `hue`, `saturation`, `color`, `luminosity` | Unchanged |

## Geometry and paint order

| Input | Contract and comparison |
| --- | --- |
| [Canvas](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L7031) | Start at save count 1. Track transform and clip per save. `saveLayer` composites the group at restore. Record nullable bounds separately from clipping. `clipRect` defaults to intersection and anti-aliasing. Record difference clips explicitly. |
| [Path](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2903) | Preserve subpaths, absolute and relative control points, conic weight, winding, closure, boolean operations and transforms. The canvas arc uses radians. `arcToPoint` uses degrees for ellipse rotation. Capture metrics after each mutation. |
| [BorderSide](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L65), [BoxShadow](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_shadow.dart#L32) | Default solid black width 1 inside. Width ≥ 0, zero can be a hairline. Alignment −1, 0 and 1 denote inside, center and outside. Preserve fractional values, logical start/end, shadow offset, spread, blur radius and style. |
| [BoxDecoration](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_decoration.dart#L572) | Rectangle by default. Paint shadows, background paint, image and border in order. Check color with gradient on one paint, direction-aware radii and background blend. A circle with border radius fails debug validity. Check child clipping separately. |

## Gradients, images and programs

| Input | Resolution boundary |
| --- | --- |
| [LinearGradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L397), [RadialGradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L676), [SweepGradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L1003) | Default linear direction is center left to center right. Default radial center is the middle, radius 0.5 of the short side and focal radius 0. Sweep defaults to 0 through 2π radians. Resolve directional alignment, bounds and local transform. Default tile mode is `clamp`. |
| [Gradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L207), [dart:ui.Gradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5325) | Framework colors with omitted stops get even positions. The engine constructor with omitted stops requires exactly 2 colors. A supplied list must match the color count. Preserve coincident stops, input order and values outside [0, 1] separately from their effective positions. |
| [Image](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L353), [FadeInImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L92), [Icon](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L74) | Resolve provider, package, bundle, pixel ratio, variant, intrinsic dimensions, decode target, loading, first frame, animation, error, label and gapless replacement. Trace font code point, family, package, variations and direction for glyphs. Unknown assets remain unresolved with the network off. |
| [Image.asset](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L710), [AssetImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L328), [ResizeImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1259) | Explicit scale selects an exact asset. Otherwise check manifest and configuration. Compare cache width and height with `useLogicalCacheSize`, default false. Track the [stream](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L360) key and frame lifetime. |
| [DecorationImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L391), [paintImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L586) | Use the available main frame or placeholder. Multiply decoration scale by image scale. Initial opacity and decoration scale are 1, alignment center, sampling medium, no repeat, no mirroring or anti-aliasing. Absent fit resolves to `scaleDown` without a center slice and `fill` with one. Check the source region before applying direction and repeat. |
| [ShaderMask](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L433), [BackdropFilter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L650), [ImageFiltered](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image_filter.dart#L39), [ColorFiltered](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/color_filter.dart#L36) | A shader masks child content with `modulate` by default. Backdrop starts enabled with `srcOver` and samples prior content under the active clip. Check shared backdrop keys, intermediate groups, child-only filtering and color matrix order. Preserve zero strength separately from disabled. |

[ImageFilter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4361) separates blur sigma per axis, dilation and erosion radii, matrix sampling and composition with inner applied first. [FragmentProgram](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5417) loads an asset. [FragmentShader](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5989) holds mutable uniforms and samplers. Record program identity, coordinates, backend, uniforms including arrays and matrices, sampler indices, color spaces, disposal and frame. [Shader filtering](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4464) requires Impeller. Its first `vec2` and first sampler are reserved for texture size and input. Check capability, shader contract and backend orientation separately. The 37 symbol records in the [shader rules](../../rules/input/shaders.v1.json) use `usr` and give no Flutter program trace.

[Texture](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/texture.dart#L36), [AndroidView](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L70), [UiKitView](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L313) and [PlatformViewSurface](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1390) require a separate producer. [SceneBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/compositing.dart#L550) can receive identifiers and geometry. Keep unknown content as a placeholder. Check composition, overlays, gesture ownership, semantics and disposal in the target environment.

## Frame comparisons

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| P01 | Reuse one paint for red then blue rectangles and mutate a path after drawing. | Earlier snapshots retain the old color and geometry. Reverse painter and child order as a negative control. <a id="case-p01"></a> |
| P02 | Save twice, translate then scale, restore to 1 and read the transform. | Compare the entry transform and destination clip. A missing save must expose an invalid trace. <a id="case-p02"></a> |
| P03 | Clip a round rectangle, intersect a path, then subtract a rectangle. | Compare the hole and edges with anti-aliasing on and off. Bounds alone miss the hole. <a id="case-p03"></a> |
| P04 | Two overlapping opaque shapes over transparency, group opacity 0.5 versus per-shape 0.5. | Ideal source-over overlap alpha is 0.5 versus 0.75 before quantization. Inspect layer boundaries. <a id="case-p04"></a> |
| P05 | `dstOut` over previous content on shared canvas, then isolate with `saveLayer`. | Check which destination was erased at each restore. Check `modulate` separately from `multiply` with translucent colors. <a id="case-p05"></a> |
| P06 | `Color(0x00FF0000)`, `Color.fromARGB(256, 255, 0, 0)`, then alpha 0.5. | First two are transparent red. The last packs alpha 128. Capture extended color in `rawExtendedRgba128` with the source space. <a id="case-p06"></a> |
| P07 | Use 3 colors without stops, then supply only 2 positions. | Framework omission gives [0, 0.5, 1]. Direct engine omission and the mismatched list encounter `ArgumentError`. <a id="case-p07"></a> |
| P08 | Radial gradient in 200 × 80, radius 0.5. Flip directional alignment and add a local rotation. | Initial radius 40. Compare center, focal point, seam and transform order. Test equal sweep angles in debug. <a id="case-p08"></a> |
| P09 | Stroke width 0 at pixel ratios 1 and 3, then `BorderStyle.none`. | Distinguish a device hairline, absent border, cap and join. Add a miter limit of 0 and a sharp turn. <a id="case-p09"></a> |
| P10 | 3 coordinate pairs in lines mode, then 5 raw scalars. | One segment and one unused point. [Odd scalar count](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8248) throws before conversion. <a id="case-p10"></a> |
| P11 | [Raw atlas](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8347) with 8 transform and 8 rectangle scalars, 2 colors and a mode. | Compare 2 sprites. Shorten either list or add a color and check length errors. Missing mode with colors has a debug assertion. <a id="case-p11"></a> |
| P12 | [Vertices](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6592) with strip, fan and indexed triangles. | Compare triangle order, texture coordinates, vertex color versus shader and final destination blend. Reject incomplete geometry. <a id="case-p12"></a> |
| P13 | Supply only 1× and 3× assets. Use pixel ratios 1.2, 2 and 2.1. | [Selection](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L364) gives 3×, 1×, 3× respectively. Check exact scale and missing manifest separately. <a id="case-p13"></a> |
| P14 | Center slice with fit omitted, then `cover` and `none`. | Compare nine regions against [debug constraints](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L627). Last two violate the center slice assertion. <a id="case-p14"></a> |
| P15 | Hold the asset pending, supply a placeholder, swap provider, fail, recover, advance one animated frame. | Track stream key, stale pixels, semantic label, frame index and error builder. Require evidence for each state. <a id="case-p15"></a> |
| P16 | One child filter and an overlapping backdrop under a clip. Toggle group sharing. | Compare input surfaces, order, edges and layer count. Record the enabled flag even at zero sigma. <a id="case-p16"></a> |
| P17 | Change a shader uniform between draws, then drop the sampler and change backend. | Separate valid frames, invalid filter state, unavailable capability and unloaded asset. No substitute solid fill. <a id="case-p17"></a> |
| P18 | Resize while `shouldRepaint` returns false. Change only semantics on the next delegate. | Check actual paint calls and `shouldRebuildSemantics` independently. Compare custom hit regions before and after. <a id="case-p18"></a> |
| P19 | Nested picture and laid out paragraph under nonuniform scale. | Check command provenance, baseline, image scale and clip. Pixels alone keep nested calls unknown. <a id="case-p19"></a> |
| P20 | Platform view under opacity with a texture and a floating overlay. Remove the view. | Compare IDs, allocation, z-order, focus, hit and teardown. Mark missing target pixels `unverified`. <a id="case-p20"></a> |

For each case store the recorded operation, [drawing model](source-model.md), [GPUI issue or result](../../adapters/render-gpui/src/shared/drawing.rs) and a separately produced reference with the same fonts, scale, backend and frame. Record unsupported calls by name and reason. A missing recording leaves the command unresolved. A known drawing that cannot be painted is `unrenderable` with its reason. See the [SDK API](https://api.flutter.dev/flutter/dart-ui/Canvas-class.html) and [shader guide](https://docs.flutter.dev/ui/design/graphics/fragment-shaders) for current terminology.
