[English](../en/flutter-screen-values.md) | 简体中文 | [한국어](../ko/flutter-screen-values.md)

# Flutter 依赖使用方的取值

[界面影响](flutter-screen-effects.md) · [部位](flutter-screen-parts.md) · [状态](flutter-screen-states.md) · [操作](flutter-screen-input.md) · [表格](flutter-screen-fields.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

每个输入名称及官方来源见 [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv)。下列每组举一个输入。仅在界面存在对应使用方或影响下一操作时核对效果。所有新对照均为 `unverified`。

## 绘制与位置

| ID | 输入 | SDK | 判断与对照 |
| --- | --- | --- | --- |
| <a id="fi19"></a> FI19 | 16 | [`Gradient.colors`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L181) | 两色对照省略停靠点与 (0.25, 0.75)，再重复同一点。固定盒子并旋转 π/2。按平铺模式核对中央、边界与外部。单测径向焦点及扫描角度。 |
| <a id="fi20"></a> FI20 | 6 | [`Shadow.blurSigma`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8724) | 此 SDK 中半径 0 和 10 的标准差为 0 和 6.2735。记录实际提供的量。分别改变扩展、偏移、模糊方式及颜色。检查边缘裁剪。 |
| <a id="fi21"></a> FI21 | 2 | [`FontFeature.feature`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L966) | 特性和轴标签的构造器检查长度均为 4。可变字体下对照 `tnum` 开关和 `wght` 取值。包括不支持的标签和格式错误的名称。核对实际字体及数字测量值。 |
| <a id="fi22"></a> FI22 | 20 | [`AlignmentDirectional.start`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart#L524) | 水平剩余 100，LTR 下比较对齐 −1、0、1 对应的偏移 0、50、100。改为 RTL，仅反转有方向的分量。[许可页面](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/about.dart#L1052)中缩进 2 使起始边增加 32。 |
| <a id="fi23"></a> FI23 | 6 | [`BoxConstraints.maxHeight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L182) | 宽度范围 0 到 120，首选宽度 60，比较固定 120 和无上限父级。对照紧约束与松约束的弹性份额。分别保留约束诊断和测量尺寸。 |
| <a id="fi24"></a> FI24 | 2 | [`SliverVisibility.maintainSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L685) | 隐藏子项，对比替换与保留尺寸。[盒子](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L253)和[条片](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L562)默认均为假。保留尺寸要求保留动画和状态。独立核对语义、焦点及点击。 |

## 环境与选择

| ID | 输入 | SDK | 判断与对照 |
| --- | --- | --- | --- |
| <a id="fi25"></a> FI25 | 2 | [`CupertinoDatePicker.dateOrder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L441) | 固定日期，更换区域设置，再显式覆盖日期顺序，比较列。步骤条保持当前步骤，切换横纵布局并核对连接线、内容和操作位置。 |
| <a id="fi26"></a> FI26 | 43 | [`CupertinoDynamicColor.darkHighContrastElevatedColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L926) | 组合 2 种亮度、2 种对比设置和 2 个界面层级。给 8 个分支不同颜色。系统调色板角色需要当前环境。保留固定色样作对照。 |
| <a id="fi27"></a> FI27 | 2 | [`SearchAnchor.isFullScreen`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L228) | 以[移动端默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L559)和指定局部视图打开搜索。改变尺寸，移动锚点并重新打开。核对所属浮层中的菜单位置、可见建议及焦点返回。 |
| <a id="fi28"></a> FI28 | 3 | [`BottomNavigationBar.type`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_navigation_bar.dart#L290) | 控件与主题均未指定类型时，[3 项固定、4 项移动](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_navigation_bar.dart#L822)。切换选项，覆盖类型，再单独改变旧配色标记。核对标签、宽度及背景。 |
| <a id="fi29"></a> FI29 | 6 | [`Paint.style`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1461) | 同路径比较填充和描边。记录绘制时的画笔、实际裁剪、画布变换和外部材质。只有画布引用时可见内容未定。 |
| <a id="fi30"></a> FI30 | 3 | [`RangeValues.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L921) | 轨道宽 200、间隔 20，连续拖动核对归一间距 0.1。[离散路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L1007)在这里用 0。比较手柄重合和初始值逆序，核对父级提交。 |

## 读回值与分支选择

| ID | 输入 | SDK | 判断与对照 |
| --- | --- | --- | --- |
| <a id="fi31"></a> FI31 | 17 | [`LineMetrics.baseline`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2976) | 比较单行与双行、双向混排及换字体。布局后记录行号、基线和可视文字框。对照逻辑起止与物理边，区分段落限制和字形边界。 |
| <a id="fi32"></a> FI32 | 34 | [`RRect.width`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1228) | 从 (10, 20) 到 (50, 80) 的矩形宽 40、高 60、中心 (30, 50)。保留单位及坐标系。平移和旋转后比较圆角与超椭圆角，保留原始半径。 |
| <a id="fi33"></a> FI33 | 2 | [`DateTimeRange.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date.dart#L460) | 对照单日与跨月范围。[有序范围检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date.dart#L454)允许端点相等。反序作为诊断用例。查看本地化边界和高亮单元。 |
| <a id="fi34"></a> FI34 | 5 | [`MaterialApp.themeMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L502) | 从[系统模式](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L247)切到强制浅色，再改系统亮度。记录生效主题、平台分支、Material 代际及界面实际读取的扩展和适配值。 |
| <a id="fi35"></a> FI35 | 5 | [`RenderShaderMask.shaderCallback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1152) | 同一蒙版比较两种尺寸。[回调接收局部边界](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1194)。分别要求返回的着色器和混合模式。比较无子项、不透明和半透明样本。 |
| <a id="fi36"></a> FI36 | 4 | [`DropdownMenu.decorationBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L423) | 打开并关闭菜单或底部面板。记录所选状态下的实际构建结果、图标覆盖及遮罩命中行为。无法取得时保留已知内容，仅标记受影响部位待定。 |
