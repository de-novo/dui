[English](../en/flutter-screen-input.md) | 简体中文 | [한국어](../ko/flutter-screen-input.md)

# Flutter 触摸、内容和下一操作

[界面影响](flutter-screen-effects.md) · [部位](flutter-screen-parts.md) · [取值](flutter-screen-values.md) · [状态](flutter-screen-states.md) · [表格](flutter-screen-fields.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

每个输入名称及官方来源见 [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv)。下列每组举一个输入。仅在界面存在对应使用方或影响下一操作时核对效果。所有新对照均为 `unverified`。

## 已发生的操作

| ID | 输入 | SDK | 判断与对照 |
| --- | --- | --- | --- |
| <a id="fi55"></a> FI55 | 5 | [`SystemContextMenu.anchor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L93) | 请求上下文菜单，关闭后移动选区并重开。比较请求锚点、应用菜单操作、实际显示与焦点恢复。系统菜单内容需要独立证据。 |
| <a id="fi56"></a> FI56 | 7 | [`Dismissible.direction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L153) | 沿允许轴和垂直方向拖动。各执行一次取消、拒绝及接受。保留项目标识、方向、目标局部位置、反馈和最终列表顺序。传输数据只记录可见后果。 |
| <a id="fi57"></a> FI57 | 23 | [`PointerEvent.position`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L316) | 对变换后的子项执行双指缩放和旋转。比较首尾帧映射后的局部点、比例及旋转。位置与速度样本仅在改变命中目标或最终运动时使用。 |
| <a id="fi58"></a> FI58 | 9 | [`GestureDetector.behavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1007) | 点击重叠区域中的空角与不透明子项。分别比较委托子项、不透明、半透明命中行为和手势胜者。平台视图检查[识别器类型集](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L49)与实际处理方。 |
| <a id="fi59"></a> FI59 | 1 | [`TooltipVisibility.visible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip_visibility.dart#L40) | 隐藏提示。[契约](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip_visibility.dart#L21)提到保留语义。[构建逻辑](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip.dart#L540)在可见分支内指定提示文字。切换语义排除，分别核对子项自身标签与提示消息。 |
| <a id="fi60"></a> FI60 | 5 | [`GlowingOverscrollIndicator.axis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overscroll_indicator.dart#L129) | 每个轴向都滚过首尾。在固定拉动距离观察前缘辉光或拉伸，松开后等到静止。核查切换平台时效果可变而内容顺序保持。 |

## 留在界面的内容

| ID | 输入 | SDK | 判断与对照 |
| --- | --- | --- | --- |
| <a id="fi61"></a> FI61 | 5 | [`MaterialApp.color`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L529) | 应用切换器颜色不计入普通应用内背景。固定主题，仅更改元数据。若界面也使用同色，追踪该独立路径。 |
| <a id="fi62"></a> FI62 | 7 | [`LeaderLayer.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2503) | 移动引导层并滚动祖先。在同帧记录局部与全局偏移、变换后的滚轮子项及表格单元索引。核对跟随项及命中区只移动一次。 |
| <a id="fi63"></a> FI63 | 4 | [`SelectableText.data`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/selectable_text.dart#L275) | 使用空、长及双向文字。比较普通与可选择版本。改变范围标签并保持数值。分别验证截断、可选文字和朗读值。 |
| <a id="fi64"></a> FI64 | 8 | [`ScrollView.primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L229) | 嵌套两个滚动区，比较主滚动显式真、假和[继承选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L517)。检查滚动后哪个控制器移动。主滚动为真且显式传控制器是[断言用例](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L131)。 |
| <a id="fi65"></a> FI65 | 1 | [`CupertinoSlider.divisions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L211) | 分 4 段，依次传归一拖动 0.62、0.63。[取整](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L478)得 0.5、0.75。对照[父级提交](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L236)、值不变、禁用以及 0.25 的[语义步长](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L622)。比较连续型 null 和非法 0。 |
