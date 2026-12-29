[English](../en/flutter-widget-paint.md) | 简体中文 | [한국어](../ko/flutter-widget-paint.md)

# Flutter 样式和布局核对

[输入映射](flutter-widget-roles.md) · [状态和事件](flutter-widget-state.md) · [样式和布局](flutter-widget-paint.md) · [内容和环境](flutter-widget-context.md) · [所属类型](flutter-widget-lookup.md)

[dui `4030b7f3f`](https://github.com/de-novo/dui/tree/4030b7f3fc09b2b67aa53529f0a394f6e8d767af) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

选择[输入映射](flutter-widget-roles.md)中的 `check` 及准确的构造函数。计数包括辅助类型。每行是对链接位置提出的一项对照。对同组其他成员只采用相关维度，并按其自身的[默认值](flutter-input-paths.md)与[条件](flutter-predicates.md)处理。这些对照尚未执行。

## 样式

| `check` | 输入 | 示例与位置 | 变化与独立证据 |
| --- | --- | --- | --- |
| <a id="check-color"></a> `color` | 550 | [`Card.new(color)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/card.dart#L82) [`sdk09612.2`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 对比省略颜色、局部不透明色及相同 RGB 且 Alpha 为 0的颜色。记录主题回退、表面色调与固定点的合成结果。 |
| <a id="check-paint"></a> `paint` | 187 | [`Card.new(elevation)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/card.dart#L85) [`sdk09612.5`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 固定形状与光源，将高度从 `0` 改为 `4`。检查表面效果、阴影和绘制范围，单独记录布局。 |
| <a id="check-outline"></a> `outline` | 183 | [`Card.new(shape)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/card.dart#L86) [`sdk09612.6`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 保持线宽，从直角切换为圆角。检查轮廓、描边位置、内容内缩与独立设置的裁剪。 |
| <a id="check-theme"></a> `theme` | 97 | [`Theme.new(data)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L52) [`sdk27035.2`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 嵌套两层主题并设置一个局部覆盖。只把内层改为暗色。跟踪继承依赖、解析值及未受影响的同级项。 |
| <a id="check-typography"></a> `typography` | 96 | [`Text.new(style)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L510) [`sdk46334.3`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 固定继承样式与字体文件，分别传入和省略局部字重。比较实际字体、基线、字形推进量及换行。 |
| <a id="check-resolve"></a> `resolve` | 107 | [`Switch.new(thumbColor)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L123) [`sdk26086.13`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 给选中、禁用及两者并存分别设色。对比完整状态集合与返回 `null` 的解析函数。确定最终值前检查下游回退。 |
| <a id="check-tone"></a> `tone` | 11 | [`TextField.new(keyboardAppearance)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L299) [`sdk26699.46`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 固定应用主题，请求 `light` 与 `dark`。对比文本输入配置，有条件时单独核实系统键盘。 |
| <a id="check-glyph"></a> `glyph` | 7 | [`Icon.new(fill)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L80) [`sdk40925.4`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 固定图标与字体资源。在具备相应轴的字体上对比 `0` 与 `1`，再换无此轴的字体重复。记录字形选择和实际变体。 |
| <a id="check-style"></a> `style` | 46 | [`ElevatedButton.new(style)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/elevated_button.dart#L77) [`sdk11950.6`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 仅设置一个局部属性并留空相邻属性。在相同状态下比较继承的组件值与默认值。逐属性保留来源。 |
| <a id="check-effect"></a> `effect` | 73 | [`Opacity.new(opacity)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L348) [`sdk37828.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 让子项重叠，在 `0`、`0.5` 和 `1` 下对重叠处取样。分别记录组混合、布局保留与语义。 |

## 布局

| `check` | 输入 | 示例与位置 | 变化与独立证据 |
| --- | --- | --- | --- |
| <a id="check-box"></a> `box` | 315 | [`SizedBox.new(width)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2791) [`sdk38153.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 请求宽度 `80`，父级上限分别为 `40` 和 `120`。记录传入约束、实际约束及返回尺寸。用严格约束重复。 |
| <a id="check-space"></a> `space` | 294 | [`Padding.new(padding)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2333) [`sdk38100.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 设置不同首尾内边距，再切换书写方向。跟踪实际边、子项约束、原点及外部尺寸。 |
| <a id="check-place"></a> `place` | 177 | [`Align.new(alignment)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2499) [`sdk38109.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 在 `100` × `60` 的父级中放入 `20` × `10` 的子项。双向比较居中与方向起点。检查布局后的偏移。 |
| <a id="check-arrange"></a> `arrange` | 97 | [`Row.new(mainAxisAlignment)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5727) [`sdk38554.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 固定两个宽度，让剩余宽度分别为正、0 及溢出。比较子项顺序、前导空间、间距及溢出报告。 |
| <a id="check-layout"></a> `layout` | 98 | [`Spacer.new(flex)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/spacer.dart#L45) [`sdk46073.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 在有限主轴上放入两个弹性子项。对比 `1:1` 与 `1:2`，先跟踪非弹性空间。无界约束另列为反例。 |
| <a id="check-scroll"></a> `scroll` | 146 | [`Viewport.new(anchor)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/viewport.dart#L65) [`sdk47326.4`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 在带键的中心两侧放置分片。在相同滚动偏移下比较锚点 `0` 与 `0.5`。记录可见范围、原点和长度。 |
| <a id="check-clip"></a> `clip` | 144 | [`ClipRect.new(clipBehavior)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L973) [`sdk37898.3`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 让绘制越过边缘。在允许时比较 `none` 与 `hardEdge`。分别检查边缘像素、命中路径、语义范围和布局变化。 |
| <a id="check-fit"></a> `fit` | 24 | [`Image.new(fit)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L382) [`sdk41025.13`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 将 `2:1` 的来源放入正方形框，对比 `contain` 和 `cover`。保留源裁剪、目标矩形及空白或被裁区域。 |
| <a id="check-transform"></a> `transform` | 46 | [`Transform.rotate(angle)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1639) [`sdk38005.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 围绕非中心原点对比零旋转与四分之一转。记录原布局框、变换后角点、指针逆变换坐标与裁剪。 |
| <a id="check-writing"></a> `writing` | 99 | [`Text.new(maxLines)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L524) [`sdk46334.12`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 固定宽度、文字与字体。设置换行和溢出策略，对比一行与两行。保存换行点、省略号、基线以及完整语义标签。 |
