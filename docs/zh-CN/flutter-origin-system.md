[English](../en/flutter-origin-system.md) | 简体中文 | [한국어](../ko/flutter-origin-system.md)

# Flutter 系统与引擎值

[分析结果](flutter-origins.md) · [表格说明](flutter-origin-fields.md) · [对象值](flutter-origin-objects.md) · [几何与布局](flutter-origin-geometry.md) · [时序变化](flutter-origin-session.md) · [同名项](flutter-origin-spelling.md)

[dui `448fb8562`](https://github.com/de-novo/dui/tree/448fb856256a5aec3d160c156a64726b565a467c) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

这 `62` 个键要保留取值来源、单位和读取时间。每组链接至首项声明，其他位置用 `fr` 查 [`keys`](../evidence/flutter/3.50.4/origins/keys.tsv) 。所提对照均为 `unverified`。

[`keys`](../evidence/flutter/3.50.4/origins/keys.tsv) · [`dispatch`](../evidence/flutter/3.50.4/origins/dispatch.tsv) · [`bindings`](../evidence/flutter/3.50.4/origins/bindings.tsv) · [`members`](../evidence/flutter/3.50.4/origins/members.tsv) · [`writes`](../evidence/flutter/3.50.4/origins/writes.tsv) · [`uses`](../evidence/flutter/3.50.4/origins/uses.tsv)

## 视图与配置

| ID | `fr` | 首项声明 | 来源与限制 | 核对建议 |
| --- | --- | --- | --- | --- |
| `FO01` | `fr0263`, `fr0269–0271`, `fr0395–0398` | [`Display.size`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart#L31) | `Display.size` 是整个显示器的物理像素尺寸，视图可能只占一部分。[指标处理](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L223)对每条边取 `viewPadding − viewInsets` 和零的较大值。初始边距为零。圆角半径可空。 | 固定视图与密度。底边 `24`，遮挡取 `0 → 10 → 32`，换算前应为 `24 → 14 → 0`。区分缺失的半径和测得的零。 |
| `FO02` | `fr0303–0309`, `fr0347–0349` | [`PlatformDispatcher.letterSpacingOverride`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1160) | [初始配置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1905)使用 `light`、`1.0` 和可选间距覆盖。取首个区域设置，空列表得到 `und`。`SingletonFlutterWindow` 委托给分发器。 | 交换前两个区域设置。分别更改亮度和缩放。仅在宿主接受时分别记录各间距覆盖的缺省、零与正值。在同次更新中比对委托值。 |
| `FO03` | `fr0353–0372` | [`SystemColorPalette.accentColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1763) | [浅色和深色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1743)存储 `brightness`。此源文件中另 `19` 个调色板取值器[抛出异常](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1768)。 | 逐个探测访问并保留错误。不得用 Material [配色](flutter-palette.md)填补平台值。 |

## 解码与绘制

| ID | `fr` | 首项声明 | 来源与限制 | 核对建议 |
| --- | --- | --- | --- | --- |
| `FO04` | `fr0274`, `fr0276–0277` | [`FrameInfo.image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2337) | [帧](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2325)持有图像句柄。[私有构造函数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1975)接收整数宽高。区分这些像素、描述符尺寸和逻辑目标尺寸。 | 对同一字节分别请求调整尺寸和保留原状。记录帧序号、解码尺寸、缩放与释放。单独核对 [`FO60`](flutter-origin-spelling.md)。 |
| `FO05` | `fr0338`, `fr0350` | [`Rect.size`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L708) | `Rect.size` 使用有符号的边之差。`Size.aspectRatio` 在高度非零时相除。高度为任一符号的零时，正负宽度分别得到 `+∞`、`−∞`，其余得到 `0`。 | 反转左右边。组合宽度 `−2, 0, 2` 和高度 `2, +0.0, −0.0`。在转换模型前明确标记非有限值。 |
| `FO06` | `fr0287–0298` | [`Paint.blendMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1433) | 新建 `Paint` 使用 `fill`、不透明黑、`srcOver`、开启抗锯齿、关闭反色、质量 `none`，无颜色与图像滤镜。描边初值为宽度 `0`、`butt` 和 `miter`。[斜接读取](flutter-accessors.md)返回编码差值。 | 比较填充与描边。上限 `4` 和 `6` 对应读取 `0` 和 `2`。单独核对[引擎加法](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/paint.cc#L180)。保留浮点精度和滤镜顺序。 |
| `FO07` | `fr0299–0300` | [`Paragraph.height`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L3043) | 原生段落[报告](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text/paragraph.cc#L29)最大布局宽度和高度。最长行与 `TextPainter` 内容宽度单独观测。 | 在 `160` 和 `320` 下排布相同字形。放大文字再重复。比较指标前记录换行位置和字体标识。 |
| `FO08` | `fr0302` | [`Path.fillType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2918) | `Path.fillType` 默认为 `nonZero`。Dart 索引来自[原生路径状态](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/path.cc#L39)。 | 固定两个方向相同的嵌套轮廓。切换为 `evenOdd`。分别比较中心包含关系和像素。 |

## 资源与平台变化

| ID | `fr` | 首项声明 | 来源与限制 | 核对建议 |
| --- | --- | --- | --- | --- |
| `FO09` | `fr2575` | [`ImageCache.maximumSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L96) | `ImageCache.maximumSize` 默认 `1000` 项。写入时断言非负，改为 `0` 调用 `clear`，其他更改检查缓存上限。 | 放入两个键，将上限依次降到 `1`、`0`。区分字节数、待处理项和存活句柄。`−1` 只作断言案例。 |
| `FO10` | `fr2609` | [`ShaderWarmUp.size`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/shader_warm_up.dart#L61) | `ShaderWarmUp.size` 的基类实现返回 `100 × 100`。移动范围内未选到具体子类。 | 仅在应用子类已知时记录继承和重写尺寸。该表面不计入屏幕边界。 |
| `FO11` | `fr3651` | [`SystemTextScaler.textScaleFactor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2541) | [构造](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2522)时保存分发器缩放系数。`scale` 请求分发器转换给定字号。单个系数无法描述所有非线性结果。 | 无障碍设置更改前后使用字号 `12, 16, 32`。比较旧对象、新对象与实际布局。记录不可用的平台调用。 |
| `FO12` | `fr3000` | [`SystemContextMenuController.isVisible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2923) | 仅当本控制器是最近显示者且系统未隐藏菜单时才可见。[重复请求](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3052)检查目标和菜单项。 | 在支持的宿主上追踪显示、重复、系统隐藏与重开。区分控制器标志与原生界面证据。 |
