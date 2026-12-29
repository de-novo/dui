[English](../en/flutter-screen-parts.md) | 简体中文 | [한국어](../ko/flutter-screen-parts.md)

# Flutter 可见部位及控件

[界面影响](flutter-screen-effects.md) · [取值](flutter-screen-values.md) · [状态](flutter-screen-states.md) · [操作](flutter-screen-input.md) · [表格](flutter-screen-fields.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

每个输入名称及官方来源见 [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv)。下列每组举一个输入。仅在界面存在对应使用方或影响下一操作时核对效果。所有新对照均为 `unverified`。

## 状态引起的部位变化

| ID | 输入 | SDK | 判断与对照 |
| --- | --- | --- | --- |
| <a id="fi01"></a> FI01 | 27 | [`InputDecoration.maintainHintSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L3202) | 从空值开始，聚焦、输入、清空。[默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2806)保留提示尺寸，释放标签尺寸。分别反转。长提示下查看浮动缺口、焦点填充、基线和下一行。 |
| <a id="fi02"></a> FI02 | 12 | [`CupertinoSwitch.activeThumbImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L281) | 分开记录图像加载、解码像素和失败。对[Cupertino 滑块](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L1148)比较略低于 0.5 与等于 0.5 的位置。分别核对非活动图到活动图的切换和最终提交值。 |
| <a id="fi03"></a> FI03 | 17 | [`CheckboxListTile.isThreeLine`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox_list_tile.dart#L418) | 中性密度下 1、2、3 行的[目标高度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L1493)为 56、72、88，紧凑时为 48、64、76。带副标题核对显式最小值、大字及实测高度。 |
| <a id="fi04"></a> FI04 | 27 | [`VisualDensity.horizontal`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3282) | 沿密度单轴改变为 [−4、0、4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3195)，核对各组件约束。比较紧凑外形和实际点击区。单独测试迷你版和尺寸变体。 |
| <a id="fi05"></a> FI05 | 40 | [`ColorScheme.primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L833) | 在明暗配色中各更改一个角色。对比禁用、错误和选中表面，再固定局部颜色。仅记录实际读取该角色的部位及其前景色。 |
| <a id="fi06"></a> FI06 | 6 | [`LinearProgressIndicator.trackGap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L499) | 在进度 0、0.5、1 时比较间隔 0 和 4。交叉 Material 2、3 和 `year2023` 两值。[注释](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L492)排除 Material 2，但[线性解析](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L619)在标记为假时可能传递显式间隔。判定前核对[绘制的间隔](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L267)。另查圆形。 |
| <a id="fi07"></a> FI07 | 23 | [`SliderThemeData.thumbShape`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_theme.dart#L487) | 从端点拖过刻度。比较隐藏与自定义滑块、圆头与有间隔的轨道、按下浮层和值指示器。范围型让双柄靠拢，检查活动端。 |
| <a id="fi08"></a> FI08 | 2 | [`ExpandIcon.isExpanded`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/expand_icon.dart#L53) | 展开、收起、恢复。静止时核对控制器状态、图标旋转、子项高度及无障碍操作。以只切换图标为对照检查面板切换缺失。 |
| <a id="fi09"></a> FI09 | 6 | [`CupertinoRadio.useCheckmarkStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/radio.dart#L189) | 为选中单选项和开关启闭 Cupertino 样式。保持所选值，分别更改局部主题和平台。核对可见符号及下次可用点击。 |

## 边界、颜色及字体

| ID | 输入 | SDK | 判断与对照 |
| --- | --- | --- | --- |
| <a id="fi10"></a> FI10 | 4 | [`CupertinoListSection.type`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_section.dart#L329) | 对照分组区与内嵌区。在两个方向检查相邻选择器列的首尾端，关闭切换组边框后核对外侧及共用描边。 |
| <a id="fi11"></a> FI11 | 5 | [`MaterialBanner.forceActionsBelow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/banner.dart#L223) | 用单个及多个横幅操作，强制下行后调整大小。比较导航上方浮动和固定提示条。将侧栏顶部与底部固定项和滚动目的地分开核对。 |
| <a id="fi12"></a> FI12 | 8 | [`FlutterLogoDecoration.style`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/flutter_logo.dart#L74) | 仅在实际显示时反转角标，改变标志尺寸或网格间距及细分。核对裁剪与方向。排除不可见的调试辅助项。 |
| <a id="fi13"></a> FI13 | 10 | [`CupertinoDynamicColor.alpha`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L1170) | 对照透明度字节 0、128、255 以及除以 255 的不透明度。舍入前保留浮点分量、色彩空间和当前动态分支。叠加在两种底色上。 |
| <a id="fi14"></a> FI14 | 12 | [`TextHeightBehavior.applyHeightToFirstAscent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1523) | 双行文本独立切换首行上升部与末行下降部，再强制支撑行高。检查基线、重音符裁剪和固定输入框内垂直对齐。 |
| <a id="fi15"></a> FI15 | 2 | [`TextScaler.textScaleFactor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L47) | 在相同无障碍设置下获取 12 和 32 的[缩放尺寸](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L45)，保存两个结果。确认线性前只将已弃用系数用作估计。 |
| <a id="fi16"></a> FI16 | 20 | [`AutomaticNotchedShape.guest`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/notched_shapes.dart#L170) | 对照正方形与宽矩形。分别更改星形旋转、尖角圆度或线性边长度。检查外路径、内路径以及增加凹口客体的效果。 |
| <a id="fi17"></a> FI17 | 25 | [`BorderSide.strokeAlign`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L160) | 同宽下核对[内侧 −1、居中 0、外侧 1](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L167)。比较发丝线与无描边。反转非对称角，独立测量内容边距和绘制边界。 |
| <a id="fi18"></a> FI18 | 8 | [`DataTable.showBottomBorder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L757) | 先用 2 × 2 表再改为单行。分别改变内部横纵分隔线并切换末行底边框。检查圆角外边有无重复描边。 |
