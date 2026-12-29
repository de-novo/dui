[English](../en/flutter-paint.md) | 简体中文 | [한국어](../ko/flutter-paint.md)

# Flutter 绘制、绘图记录与资源

阅读表格前请核对[尖角限制](flutter-accessors.md)。该 SDK 版本的默认描边限制与取值方法的返回值不同。

[W45–W48 与 W53](flutter-widget-scenarios.md)的 [SDK 快照](flutter-audit.md)与 [DUI 基线](https://github.com/de-novo/dui/tree/2533adf13b631aad0ce9aeac82ed48e347987050)。P01–P20 为对照方案。未运行绘制器、程序或设备。

## 从组件到调用

[CustomPaint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L847) 无子项时请求受约束的 `Size.zero`。`isComplex` 和 `willChange` 都默认为假，用来提示缓存。[RenderCustomPaint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L636) 依次绘制背景、子项和前景。按每次调用保存偏移、尺寸、裁剪、变换、可变参数快照、父图层与内容边界。

[绘制器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L206)通知可以跳过构建和布局。`shouldRepaint` 比较委托，尺寸改变也能单独触发绘制。分别检查[语义委托](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L244)与[命中测试](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L557)。返回 null 时背景默认命中，前景默认未命中。

[Canvas](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6877) 声明了 39 个公开方法，不计工厂和继承成员。按[绘制规则](../../rules/input/drawing.v1.json)中 `Flutter/dart:ui.Canvas.` 后的名称精确比较。以下按操作分组列出 26 个匹配。

| 操作 | SDK |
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

## 其余 13 个方法

| SDK | 判定 |
| --- | --- |
| `getSaveCount`, `getTransform`, `getLocalClipBounds`, `getDestinationClipBounds` | 读取栈、矩阵和保守边界。若结果影响后续调用，保留依赖。 |
| `restoreToCount` | 修改状态。需知道调用前深度、目标深度与图层边界。 |
| `drawDRRect` | 保留内外圆角矩形、半径和孔洞，分别检查填充规则与描边。 |
| `drawImageNine` | 需要源像素中心区域、目标矩形和拉伸区间。 |
| `drawPicture`, `drawParagraph` | 需要嵌套绘制证据或已布局的文本段、字体与偏移。 |
| `drawRawPoints` | 验证坐标对后可考虑转换为点列表。保留模式、线帽和发丝线。 |
| `drawAtlas`, `drawRawAtlas` | 保留精灵矩形顺序、变换、颜色、内部混合、画笔与剔除。 |
| `drawShadow` | 保留路径、高度、遮挡物不透明度、比例和光源假设。需平台对照。 |

## 另外 12 条绘制路径

| 操作 | SDK |
| --- | --- |
| `clipPath` | `rendering.ClipPathLayer.clipPath`, `rendering.ClipRRectLayer.clipRRect`, `rendering.ClipRSuperellipseLayer.clipRSuperellipse`, `rendering.ClipRectLayer.clipRect` |
| `foreground` | `rendering.RenderCustomPaint.foregroundPainter`, `rendering.RenderEditable.foregroundPainter`, `widgets.CustomPaint.foregroundPainter` |
| `background` | `rendering.RenderEditable.painter` |
| `contentMask` | `rendering.RenderShaderMask.shaderCallback`, `rendering.ShaderMaskLayer.shader`, `widgets.ShaderMask.shaderCallback` |
| `calls` | `widgets.SnapshotWidget.painter` |

[原生接收者清单](flutter-declarations.md)中也出现的只有 `rendering.RenderShaderMask.shaderCallback` 和 `widgets.ShaderMask.shaderCallback`。此表没有 `widgets.CustomPaint.painter` 和 `rendering.RenderCustomPaint.painter` 的独立键。[调用转换器](../../crates/dui-native-map/src/drawing/calls/mod.rs) 接收已记录的调用。计入观测前需单独证明各生产端。

[PictureRecorder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8612) 结束记录。[Picture](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8444) 声明的公开方法 `toImage`、`toImageSync`、`dispose` 管理栅格化与生命周期。没有遍历原始调用的公开接口。离屏图像可以对照像素，无法还原路径、输入名称、事件目标或归属。

## 画笔与颜色取值


[Paint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1288) 有 14 对读写属性、2 个构造函数和 `toString`。`Paint.from` 取复制时的来源。下表比较新实例的初值和 `dart:ui.Paint` 的直接接收路径目标。`context` 是规则判定，横线表示无此路径。

| SDK | 初值 | DUI |
| --- | --- | --- |
| `isAntiAlias` | `true` | `edgeRendering` |
| `color` | `0xFF000000` | `context` |
| `blendMode` | `srcOver` | `blendMode` |
| `style` | `fill` | `context` |
| `strokeWidth` | `0.0` | `strokeWidth` |
| `strokeCap` | `butt` | `strokeLineCap` |
| `strokeJoin` | `miter` | `strokeLineJoin` |
| `strokeMiterLimit` | [描边 `4.0`，取值 `0.0`](flutter-accessors.md) | `strokeMiterlimit` |
| `maskFilter` | `null` | — |
| `filterQuality` | `none` | `imageSampling` |
| `shader` | `null` | — |
| `colorFilter` | `null` | `filter` |
| `imageFilter` | `null` | `filter` |
| `invertColors` | `false` | `filter` |

| 类型 | 取值 |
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

[Color](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L132) 把低 32 位读为 ARGB。`fromARGB` 对每个整数取低 8 位。`fromRGBO` 对 RGB 取低位并保留浮点不透明度。`from` 存储浮点分量，通常透明通道在 [0, 1]，默认 `sRGB`。`extendedSRGB` 的 RGB 可以超出此范围。保留原始分量、色彩空间与预乘状态。[打包](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L221) 将各通道乘以 255，舍入后限制到 [0, 255]。会损失精度及色彩空间标记。

[混合模式表](../../rules/input/flutter-blends.v1.json)恰好覆盖 [SDK 的 29 个值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L582)。[图层默认值](../../crates/dui-native-map/src/flutter/defaults.rs)会查询此表。下表先列改名项，再列同名项。使用词汇不同的 [DrawBlend](../../crates/dui-core/src/source_model/drawing.rs) 前需核查混合阶段、源、目标及覆盖范围。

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
| `clear`, `xor`, `plus`, `modulate`, `screen`, `overlay`, `darken`, `lighten`, `difference`, `exclusion`, `multiply`, `hue`, `saturation`, `color`, `luminosity` | 同名 |

## 几何与绘制顺序

| 输入 | 条件与对照 |
| --- | --- |
| [Canvas](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L7031) | 保存深度从 1 开始。逐层跟踪变换和裁剪。`saveLayer` 在恢复时合成整组。可空边界与裁剪分开记录。`clipRect` 默认求交并抗锯齿。显式标注差集裁剪。 |
| [Path](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2903) | 保留子路径、绝对和相对控制点、圆锥曲线权重、绕向、闭合、布尔运算和变换。画布圆弧使用弧度，`arcToPoint` 的椭圆旋转使用度。每次修改后重新获取度量。 |
| [BorderSide](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L65), [BoxShadow](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_shadow.dart#L32) | 默认内侧黑色实线，宽 1。宽度 ≥ 0，零也可能表示发丝线。对齐 −1、0、1 分别为内侧、居中、外侧。保留小数、逻辑起止边、阴影偏移、扩展、模糊半径与样式。 |
| [BoxDecoration](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_decoration.dart#L572) | 默认矩形。按阴影、背景画笔、图像、边框顺序绘制。核查同一画笔的颜色与渐变、方向相关半径和背景混合。圆形设置圆角半径会触发调试检查。另查子项裁剪。 |

## 渐变、图像与程序

| 输入 | 解析边界 |
| --- | --- |
| [LinearGradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L397), [RadialGradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L676), [SweepGradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L1003) | 线性默认从左中到右中。径向默认居中，半径为短边的 0.5 倍，焦点半径为 0。扫描渐变默认为 0 至 2π 弧度。解析方向、边界和局部变换。平铺默认 `clamp`。 |
| [Gradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L207), [dart:ui.Gradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5325) | 框架省略色标时产生均匀位置。引擎构造函数省略色标时须恰有 2 个颜色。指定色标时长度须与颜色数一致。重复位置、输入顺序及 [0, 1] 以外的值与生效位置分开记录。 |
| [Image](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L353), [FadeInImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L92), [Icon](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L74) | 核实提供者、包、资源包、像素比、变体、固有大小、解码目标、加载、首帧、动画、错误、标签与无缝替换。字形跟踪码位、字体族、包、可变轴和方向。断网时未知资源保持未解析。 |
| [Image.asset](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L710), [AssetImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L328), [ResizeImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1259) | 显式比例选取确切资源。否则检查清单与环境。将缓存宽高与默认关闭的 `useLogicalCacheSize` 对照。跟踪[图像流](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L360)键和帧生命周期。 |
| [DecorationImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L391), [paintImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L586) | 主帧可用时优先使用，否则使用占位。装饰比例乘以图像比例。初始不透明度和装饰比例为 1，居中、中等采样，不重复、不镜像、不抗锯齿。未指定适配时，无中心切片用 `scaleDown`，有切片用 `fill`。在方向与重复前检查源区域。 |
| [ShaderMask](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L433), [BackdropFilter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L650), [ImageFiltered](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image_filter.dart#L39), [ColorFiltered](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/color_filter.dart#L36) | 着色器遮罩默认对内容使用 `modulate`。背景滤镜默认启用并用 `srcOver`，在当前裁剪下采样之前的内容。检查共享背景键、中间分组、仅子项滤镜和颜色矩阵顺序。区分零强度和禁用。 |

[ImageFilter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4361) 区分各轴模糊参数、膨胀和腐蚀半径、矩阵采样及先内后外的组合。[FragmentProgram](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5417) 加载资源。[FragmentShader](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5989) 保存可变统一变量与采样器。记录程序标识、坐标、后端、数组与矩阵等统一变量、采样器索引、色彩空间、销毁和帧。[着色器滤镜](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4464) 要求 Impeller，首个 `vec2` 和采样器保留给纹理大小和输入。分别检查能力、着色器契约与后端方向。[着色器规则](../../rules/input/shaders.v1.json)的 37 条符号记录使用 `usr`，没有 Flutter 程序轨迹。

[Texture](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/texture.dart#L36)、[AndroidView](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L70)、[UiKitView](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L313) 与 [PlatformViewSurface](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1390) 需要独立生产者。[SceneBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/compositing.dart#L550) 可接收标识和几何。内容未知时保留占位。在目标环境核查合成、覆盖层、手势归属、语义和销毁。

## 帧对照

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| P01 | 同一画笔先画红色再画蓝色矩形，绘制后修改路径。 | 早期快照应保留原颜色与几何。交换绘制器和子项顺序作反例。 <a id="case-p01"></a> |
| P02 | 保存两次，平移后缩放，恢复到 1 并读取变换。 | 比较入口变换和目标裁剪。缺少保存时报告轨迹无效。 <a id="case-p02"></a> |
| P03 | 裁剪圆角矩形，与路径求交，再减去矩形。 | 开关抗锯齿比较孔洞与边缘。仅凭边界无法识别孔洞。 <a id="case-p03"></a> |
| P04 | 透明底上重叠不透明图形，比较整组 0.5 与逐个 0.5 的不透明度。 | 量化前源覆盖重叠区的理论值分别为 0.5 和 0.75。检查图层边界。 <a id="case-p04"></a> |
| P05 | 共享画布对已有内容用 `dstOut`，再用 `saveLayer` 隔离。 | 逐次恢复检查擦除了哪个目标。以半透明色分别核对 `modulate` 和 `multiply`。 <a id="case-p05"></a> |
| P06 | 依次用 `Color(0x00FF0000)`、`Color.fromARGB(256, 255, 0, 0)` 和透明通道 0.5。 | 前两项均为透明红。最后打包的透明通道为 128。使用 `rawExtendedRgba128` 与源色彩空间记录扩展色。 <a id="case-p06"></a> |
| P07 | 用 3 个颜色，先省略色标，再只给 2 个位置。 | 框架省略得到 [0, 0.5, 1]。直接引擎省略和长度不匹配触发 `ArgumentError`。 <a id="case-p07"></a> |
| P08 | 200 × 80 区域放半径 0.5 的径向渐变，反转方向并增加局部旋转。 | 初始半径 40。比较中心、焦点、接缝和变换顺序。调试下测试起止角相等。 <a id="case-p08"></a> |
| P09 | 像素比 1 和 3 下画宽 0 的线，再用 `BorderStyle.none`。 | 区分设备发丝线、无边框、线帽与连接。加入斜接限制 0 和急转。 <a id="case-p09"></a> |
| P10 | 线模式中放 3 对坐标，再给 5 个原始标量。 | 一个线段，余一个点。[奇数标量](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8248)在转换前抛错。 <a id="case-p10"></a> |
| P11 | [原始图集](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8347)使用 8 个变换值、8 个矩形值、2 个颜色和模式。 | 比较 2 个精灵。缩短任一列表或增加颜色，检查长度错误。提供颜色而省略模式有调试断言。 <a id="case-p11"></a> |
| P12 | 以条带、扇形、索引三角形绘制[顶点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6592)。 | 比较三角形顺序、纹理坐标、顶点颜色与着色器及最终目标混合。拒绝不完整几何。 <a id="case-p12"></a> |
| P13 | 仅给 1× 和 3× 资源，像素比设为 1.2、2 和 2.1。 | [选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L364)依次为 3×、1×、3×。另查指定比例与清单缺失。 <a id="case-p13"></a> |
| P14 | 中心切片先省略适配，再给 `cover` 和 `none`。 | 对照九个区域与[调试约束](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L627)。后两项违反中心切片断言。 <a id="case-p14"></a> |
| P15 | 依次等待资源、放占位、切换提供者、失败、恢复、推进一帧动画。 | 跟踪图像流键、旧像素、语义标签、帧索引和错误构建器。每个状态均需证据。 <a id="case-p15"></a> |
| P16 | 裁剪内放子项滤镜与交叠的背景滤镜，切换分组共享。 | 比较输入表面、顺序、边缘与层数。模糊参数为零时也记录启用标志。 <a id="case-p16"></a> |
| P17 | 调用间改变统一变量，再移除采样器并切换后端。 | 区分有效帧、无效滤镜状态、能力缺失与未加载资源。不用纯色代替。 <a id="case-p17"></a> |
| P18 | `shouldRepaint` 返回假时调整尺寸，下一委托仅改变语义。 | 独立检查实际绘制调用与 `shouldRebuildSemantics`。比较自定义命中区前后差异。 <a id="case-p18"></a> |
| P19 | 非均匀缩放下绘制嵌套图像和布局完成的段落。 | 检查命令来源、基线、图像比例与裁剪。仅有像素时内部调用仍未知。 <a id="case-p19"></a> |
| P20 | 带透明度的平台视图叠加纹理与浮层，再移除视图。 | 比较标识、分配、层级、焦点、命中和销毁。目标像素缺失标为 `unverified`。 <a id="case-p20"></a> |

逐例记录原始操作、[绘制模型](source-model.md)、[GPUI 问题或结果](../../adapters/render-gpui/src/shared/drawing.rs)以及字体、比例、后端和帧相同的独立参照。无法支持的调用记录名称与原因。缺少记录时命令未解析。已知图形无法绘制时标 `unrenderable` 并注明原因。术语参照 [SDK API](https://api.flutter.dev/flutter/dart-ui/Canvas-class.html) 和[着色器指南](https://docs.flutter.dev/ui/design/graphics/fragment-shaders)。
