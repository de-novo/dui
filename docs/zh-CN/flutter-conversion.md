[English](../en/flutter-conversion.md) | 简体中文 | [한국어](../ko/flutter-conversion.md)

# Flutter 取值转换与 Rust 判定

[按接收者、规则、分支或属性查询](flutter-registry.md) · [核对案例](flutter-registry-cases.md)

采用[同一版本](flutter-model.md)和 [SDK 基准](flutter-audit.md)。[#2033](https://github.com/de-novo/dui/issues/2033) 的核查单位取决于问题。共享读取器只计一次，规则应用按各自定义处计一次，别名条件分别计算。[SDK 取值域](flutter-values.md)、规则接受、版本化模型、几何、绘制与原始证据分开记录。


## 标识和分母

| 判定 | 版本内键 | 计数 | 限制 |
| --- | --- | --- | --- |
| Rust 分派 | [范围](../../crates/dui-native-map/src/areas.rs)、值或组、`kind` | 57 | 48 个值与 9 个组注册。30 个名称也在其他平台原生定义中使用，27 个在此仅用于 Flutter。 |
| 输入定义 | [注册表](../../rules/input/native.v1.json)的 `input` | 366 | 包括 6 个无写入。 |
| 写入位置 | 定义与 `single`、`writes` 从 0 开始的索引或 `list` | 612 | 188 个单项、423 个索引项和 1 个列表。 |
| 生效写入分支 | 位置、`by` 分支或 `-`、有效 `kind` | 634 | 19 个位置有 47 个分支，6 个明确跳过，41 个选择。跳过项也保留作负向核查。 |
| 取值查找 | 分支与 `values` 键 | 485 | 207 个分支有查找表，另有 62 个用 `constant`。两者均非 SDK 域大小。 |
| 别名绑定 | [路径](../../rules/input/native-inputs/flutter.v1.json)、定义、`on`、`state` | 2,251 | 共享读取器，保留各自暴露路径。 |

集合有重叠，不相加。634 个分支按去掉 `Flutter/` 的写法、位置、分支和种类构成行。四个字符串按码点字典序排列。以制表符连接，行末 LF，无表头。UTF-8 SHA-256 为 `fdfa92573649e7d1c709f9d7b62a7841c38bc3d84f5adebee8c73aa7770cb6ff`。版本对照前保留继承设置、跳过、默认值、缺失、取消、值、常量、优先级及依赖等属性。


## 值读取器和组读取器


按链接定位注册。`V` 接收值与规则上下文，`G` 组合事实。在该注册表内 `S` 表示多个工具包使用，`F` 仅 Flutter 使用。数量为该种类的分支数和不同可达属性数。示例为定义，末列为条件或核查。值读取前先核实[常量查找](../../crates/dui-native-map/src/foundation/convert.rs)，认定支持前检查[元素条件](../../crates/dui-native-map/src/inputs/register.rs)。

| `kind` | 范围 | 分支 | 属性 | 示例 | 边界或核查 |
| --- | --- | --- | --- | --- | --- |
| [`givenOutline`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/drawing/mod.rs#L58) | `VF` | 2 | 2 | `widgets.ClipPath.clipper` | 空值取 `none`，要求一种已解析轮廓，核查裁剪和路径坐标。 |
| [`unitRect`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/drawing/mod.rs#L82) | `VS` | 1 | 1 | `widgets.Image.centerSlice` | 归一化图像边缘和原点。核实单位正方形、空及越界，容差 `1e-9`。 |
| [`alignmentPercent`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L274) | `VF` | 2 | 2 | `widgets.Transform.alignment` | 各已解析轴取 `(n + 1) × 50` 百分比。 |
| [`constant`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L264) | `VS` | 62 | 41 | `cupertino.CupertinoButton.focusColor` | 同伴写入也取指定常量，检查条件。 |
| [`degrees`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L276) | `VS` | 1 | 1 | `widgets.AnimatedRotation.turns` | `turns × 360` 舍入至小数 6 位，单独保留动画时间。 |
| [`dp`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L283) | `VS` | 159 | 43 | `cupertino.CupertinoButton.minSize` | 乘系数和加偏移前有限 `dp` ≥ 0。 |
| [`family`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L279) | `VS` | 3 | 1 | `painting.TextStyle.fontFamily` | 非空，最多 256 个 UTF-16 单位，检查前空白与引号。 |
| [`fontWeight`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L311) | `VS` | 4 | 2 | `painting.TextStyle.fontWeight` | 无单位整数 [1,1000]，分开记录可变轴。 |
| [`fraction`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L273) | `VS` | 6 | 4 | `cupertino.CupertinoSheetTransition.topGap` | 无单位 `n` → `100n` 百分比。另查负值及 > 1。 |
| [`keyword`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L269) | `VS` | 184 | 84 | `cupertino.CupertinoDialogAction.isDefaultAction` | 试已登记键、省略及未知键，保留原拼写和单位。 |
| [`keywordSet`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L272) | `VS` | 3 | 1 | `painting.TextStyle.decoration` | 检查多值、重复及表外值。 |
| [`nonnegative`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L297) | `VS` | 4 | 4 | `dart:ui.Paint.strokeMiterLimit` | 无单位 ≥ 0。检查零与负值。 |
| [`nonnegativeInteger`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L305) | `VS` | 1 | 1 | `material.TextField.minLines` | 无单位整数 ≥ 0。还需查更严的组件约束。 |
| [`number`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L293) | `VS` | 4 | 1 | `cupertino.CupertinoPicker.offAxisFraction` | 无单位有限值，依次应用系数、加值和范围。 |
| [`opacity`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L294) | `VS` | 3 | 1 | `rendering.OpacityLayer.alpha` | 缩放后 [0,1]。检查图层透明度除以 255。 |
| [`positive`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L296) | `VS` | 30 | 9 | `cupertino.CupertinoMagnifier.magnificationScale` | 无单位 > 0，拒绝零。 |
| [`positiveDp`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L285) | `VS` | 7 | 7 | `dart:ui.Paint.strokeWidth` | 有限 `dp` > 0。另查 0 的细线。 |
| [`positiveInteger`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L299) | `VS` | 3 | 2 | `material.RangeSlider.divisions` | 加值和范围检查前无单位整数 ≥ 1。 |
| [`quotedFamily`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L280) | `VF` | 1 | 1 | `widgets.Text.strutStyle` | 检查 254 字节边界、尾空格、逗号与反斜线。 |
| [`quotedText`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L281) | `VS` | 4 | 1 | `painting.TextStyle.locale` | 1–64 个 ASCII 字母、数字或连字符。比较区域分隔符。 |
| [`rgba`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L278) | `VS` | 38 | 22 | `cupertino.CupertinoButton.focusColor` | 无单位 `currentcolor` 或按 RGBA 顺序的 4 个整数分量 [0,255]。 |
| [`signedDp`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L284) | `VS` | 21 | 14 | `cupertino.CupertinoListSection.topMargin` | 同 `dp`，允许负值。 |
| [`signedInteger`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L298) | `VS` | 4 | 1 | `rendering.RenderViewportBase.paintOrder` | 无单位整数。检查负序及小数拒绝。 |
| [`uniformScale`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L277) | `VS` | 1 | 1 | `widgets.AnimatedScale.scale` | 双轴使用同一有限无单位系数。检查反射和奇异变换。 |
| [`alignmentPosition`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/typed.rs#L91) | `VF` | 1 | 1 | `widgets.Image.alignment` | 要求双轴无单位，各取 `(n + 1) / 2`。 |
| [`cornerClip`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/typed.rs#L93) | `VF` | 1 | 1 | `widgets.ClipRRect.borderRadius` | 每角水平与垂直半径，共 8 个非负 `dp`。 |
| [`flutterBlurRadius`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/typed.rs#L95) | `VF` | 1 | 1 | `painting.BoxDecoration.boxShadow` | 非负 `dp` 半径 `r`。零保持零，正值取 `2 × (0.57735r + 0.5)`。 |
| [`flutterShadows`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/typed.rs#L96) | `VF` | 3 | 1 | `painting.TextStyle.shadows` | 最多 32 个有序层，`dp` 偏移，模糊标准差的两倍。检查空列表和缺色。 |
| [`boxShadows`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L193) | `VS` | 2 | 1 | `painting.BoxDecoration.boxShadow` | 有限层列表保留绘制顺序，检查扩散、模糊样式和多色。 |
| [`circle`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L215) | `VF` | 4 | 4 | `painting.BoxDecoration.shape` | 要求宽高。检查相同尺寸与单位及矩形框。 |
| [`combination`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L218) | `VS` | 1 | 1 | `widgets.Text.textHeightBehavior` | 共同查找两个行高标志，分别测试四种组合与省略。 |
| [`edgeLine`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L214) | `VF` | 2 | 1 | `material.InputDecoration.border` | 非负宽度、已解析颜色和指定边。检查零宽与内阴影。 |
| [`equalTracks`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L202) | `VS` | 2 | 2 | `rendering.SliverGridDelegateWithFixedCrossAxisCount.crossAxisCount` | 整数轨道数 [1,1000]，比较间隔和可用空间的影响。 |
| [`families`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L201) | `VS` | 3 | 1 | `painting.TextStyle.fontFamilyFallback` | 含所需首字体共 1–64 个名称。核查引号与回退顺序。 |
| [`flutterFilter`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L196) | `VF` | 1 | 1 | `widgets.ImageFiltered.imageFilter` | 检查矩阵分支，或相同非负标准差配合省略或 `decal` 平铺模式。 |
| [`fontAxes`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L198) | `VS` | 2 | 1 | `widgets.DefaultTextStyle.style` | 每个标签 4 个可打印 ASCII 字节与数值轴设置。检查空设置。 |
| [`fontFeatures`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L197) | `VS` | 3 | 1 | `painting.TextStyle.fontFeatures` | 每个标签 4 个可打印 ASCII 字节，布尔或非负整数。 |
| [`maskGlyph`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L219) | `VS` | 1 | 1 | `material.TextField.obscuringCharacter` | 排除控制字符、双引号及反斜线后的单个标量，对照 Dart 字符串长度。 |
| [`matrix`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L216) | `VF` | 1 | 1 | `widgets.Transform.transform` | 测试 6 个仿射与 16 个空间分量、顺序、位移单位及奇异性。 |
| [`offsetPart`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L190) | `VF` | 10 | 4 | `cupertino.CupertinoMagnifier.additionalFocalPointOffset` | 从已解析偏移中选出所需坐标及其单位。 |
| [`quarterTurns`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L189) | `VF` | 2 | 1 | `rendering.RenderRotatedBox.quarterTurns` | 整数模 4，−1 映到 3。核实布局轴交换。 |
| [`reservedMargin`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L187) | `VF` | 2 | 2 | `material.MenuAnchor.reservedPadding` | 从 100 百分比减两边已解析的非负长度。 |
| [`strokeAlign`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L191) | `VF` | 2 | 1 | `material.CircularProgressIndicator.strokeAlign` | 接受 [−1,1]。核查内、中、外描边。 |
| [`strokeOffset`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L213) | `VF` | 4 | 1 | `material.InputDecoration.border` | 按宽度单位取 `width × (align − 1) / 2`。 |
| [`surfaceTint`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L220) | `VF` | 1 | 1 | `material.Material.surfaceTintColor` | 要求表面色与高度。检查透明色调和相邻高度级别。 |
| [`track`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L204) | `VF` | 1 | 1 | `widgets.Table.defaultColumnWidth` | 单条已解析默认轨道。比较固定、比例和内在大小关键字。 |
| [`tracks`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L203) | `VF` | 1 | 1 | `widgets.Table.columnWidths` | 1–1,000 条轨道。检查错误条目、显式比例与最小值。 |
| [`translateFraction`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L217) | `VF` | 1 | 1 | `widgets.AnimatedSlide.offset` | 按正确框解析两个分量，固定比例改变尺寸。 |
| [`decorationFill`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/drawing/groups.rs#L18) | `GF` | 9 | 1 | `painting.BoxDecoration.gradient` | 按方向组合渐变、颜色和图像顺序，每次移除一层。 |
| [`flutterForeground`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/drawing/groups.rs#L28) | `GF` | 1 | 1 | `widgets.Container.foregroundDecoration` | 保持透明度和裁剪，比较相同装饰在内容上下的效果。 |
| [`fontAxisSet`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/typed.rs#L101) | `GS` | 5 | 1 | `painting.TextStyle.fontVariations` | 按标签组合整组变化与单轴，测试重复和缺失。 |
| [`badgePoint`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L252) | `GF` | 2 | 4 | `material.Badge.alignment` | 锚点与偏移依赖方向、大小和徽章内容，核查镜像对齐。 |
| [`boxOffset`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L249) | `GS` | 1 | 4 | `material.PopupMenuButton.offset` | 检查整体或分量偏移及缺方向时的非零水平量。 |
| [`followerLink`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L250) | `GF` | 6 | 5 | `rendering.FollowerLayer.linkedOffset` | 跟踪图层标识、两个锚点、偏移和连接前后可见性。 |
| [`menuPoint`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L251) | `GF` | 3 | 4 | `material.MenuAnchor.alignmentOffset` | 锚点、对齐偏移及方向。改变子菜单与内边距。 |
| [`scrollbarMargins`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L248) | `GF` | 6 | 4 | `widgets.RawScrollbar.crossAxisMargin` | 按真实滚动范围检查主轴和交叉轴边距、朝向及方向。 |
| [`tooltipGap`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L253) | `GF` | 1 | 2 | `material.Tooltip.verticalOffset` | 按锚点和目标高度解析垂直间隔，核查上方与下方。 |

## 语义分歧边界


以下为特定源码路径的推断。记录产品结果前需核对完整调用、绑定和渲染器。查看[数值读取](../../crates/dui-native-map/src/foundation/kinds.rs)、[结构化取值](../../crates/dui-native-map/src/inputs/shapes.rs)、[声明读取](../../crates/dui-native-map/src/inputs/declarations/values.rs)、[绘制](../../crates/dui-native-map/src/inputs/paint.rs)与[布局](../../crates/dui-native-map/src/inputs/placement.rs)。

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| K01 | [Slider](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L209)分段数省略、0、1、999 和 1,000。分别用窄轨与宽轨重复。 | 空值允许连续模式，调试拒绝 0。加 1 后规则接受 2 与 1,000，拒绝 1,001。[绘制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L1817)比较间隔与刻度宽度的 3 倍。分开核查位置和事件增量。 <a id="case-k01"></a> |
| K02 | [掩码字符](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L330)取圆点、补充平面标量、双引号及两个字母，切换 `obscureText` | 补充平面标量的 [Dart 长度](https://api.dart.dev/dart-core/String/length.html)为 2，[Rust 标量数](https://doc.rust-lang.org/std/primitive.str.html#method.chars)为 1。双引号通过长度断言但被 `maskGlyph` 拒绝。假值跳过写入，构造仍检查长度。 <a id="case-k02"></a> |
| K03 | [Paint 描边](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1477)宽 0、0.5 与 1，在两种密度下比较再改为填充。 | SDK 的 0 宽细线未通过 `positiveDp`。保留差距并单独比较[绘制路径](flutter-paint.md)和描边适用性。 <a id="case-k03"></a> |
| K04 | [图像中心](https://api.flutter.dev/flutter/widgets/Image/centerSlice.html)大小 200 × 100 像素，倍率 2，逻辑边缘 (10,5,80,35)。逐项移除倍率、尺寸和原点证据。 | [配对事实](../../crates/dui-native-map/examples/bridge/around/scroll/measured.rs)产生 `x=0.1 y=0.1 width=0.7 height=0.6` 与向下 Y。若无显式轴，[读取器](../../crates/dui-native-map/src/drawing/image.rs)将 y 翻为 0.3。此处省略倍率默认为 1。缺少图像尺寸须明确保留。 <a id="case-k04"></a> |
| K05 | 关闭首行上升部、开启末行下降部，再独立翻转与省略 | 分别保留查找组合、所得 `textBoxTrim`、基线与实际字形边界。替换回退字体复核。 <a id="case-k05"></a> |
| K06 | [框阴影](../../crates/dui-native-map/src/inputs/paint.rs)半径从 0 到 4，两色重叠 | 检查模型模糊 0 与 5.6188，逆序后移除首层。已提供标准差时转换不同。 <a id="case-k06"></a> |
| K07 | [字间空格](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L641)为 −2、0、2 逻辑像素，再用错误或缺失单位 | `signedDp` 允许负 `dp`。比较连续空白、换行与字形位置。通用成功示例无法证明 Flutter。 <a id="case-k07"></a> |

归为交付 CLI 结果之前，检查[迁移边界](flutter-migration.md)及[全程示例](flutter-traces.md)。
