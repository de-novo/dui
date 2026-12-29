[English](../en/flutter-screen-states.md) | 简体中文 | [한국어](../ko/flutter-screen-states.md)

# Flutter 界面环境与过渡

[界面影响](flutter-screen-effects.md) · [部位](flutter-screen-parts.md) · [取值](flutter-screen-values.md) · [操作](flutter-screen-input.md) · [表格](flutter-screen-fields.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

每个输入名称及官方来源见 [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv)。下列每组举一个输入。仅在界面存在对应使用方或影响下一操作时核对效果。所有新对照均为 `unverified`。

## 可见区域

| ID | 输入 | SDK | 判断与对照 |
| --- | --- | --- | --- |
| <a id="fi37"></a> FI37 | 4 | [`MediaQueryData.orientation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L852) | 比较 399 × 400、400 × 400 与 401 × 400。[方向](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L854)仅最后一组变化。显式覆盖时间选择器方向，单独核对导航栏排列。 |
| <a id="fi38"></a> FI38 | 3 | [`CupertinoNavigationBar.brightness`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L547) | 比较明暗导航表面再覆盖亮度。记录应用表面和请求的叠层样式。最终状态图标及对比度需要操作系统证据。 |
| <a id="fi39"></a> FI39 | 1 | [`ButtonThemeData.layoutBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L226) | 旧式按钮栏只改变父按钮主题。核查[局部选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_bar.dart#L227)是否覆盖。对照显式留白与约束模式，检查[最小高度 52](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_bar.dart#L254)及换行操作。 |
| <a id="fi40"></a> FI40 | 7 | [`SliverPrototypeExtentList.prototypeItem`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_prototype_extent_list.dart#L165) | 缩放文字前后沿两轴测量[原型项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_prototype_extent_list.dart#L304)。比较实际 3 行原点和末端滚动边界。原型测量与可见项数量分别记录。 |
| <a id="fi41"></a> FI41 | 7 | [`CupertinoNavigationBar.bottom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L633) | 加入栏底槽位并折叠一半。检查首选高度、实际保留空间和工具栏不透明度。移除槽位，在两端重复并比较内容首行。 |
| <a id="fi42"></a> FI42 | 8 | [`InputDecoration.error`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L3218) | 独立加入错误、次要控件或下划线。查看高度、朗读顺序及清除状态。仅在相应滑动期间显示移除背景，确认取消后的行恢复。 |
| <a id="fi43"></a> FI43 | 7 | [`TextStyle.debugLabel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L796) | 常规移动端对照排除诊断、原始缓冲区访问、计时元数据和浏览器专用按键位置。若标签实际显示为文字，追踪真正的文字使用方。 |
| <a id="fi44"></a> FI44 | 6 | [`ModalRoute.offstage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L1937) | 比较被遮挡路由、[离屏路由](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L1945)与关闭。检查屏障可见性、模糊、输入阻止和焦点恢复。子树仍在时也可能没有绘制。 |
| <a id="fi45"></a> FI45 | 15 | [`FlutterView.padding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart#L271) | 设备像素比 2、物理边距 48，局部移除前检查逻辑值 24。分别改变键盘、旋转和屏幕特征。保留视图标识、角数据及局部环境覆盖。 |
| <a id="fi46"></a> FI46 | 11 | [`ImageInfo.scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L126) | 无额外约束时，资源宽 100 和 200 像素，倍率分别为 1、2。两者建议逻辑宽度 100。检查选中键、解码帧、适配目标及下一动画帧。 |
| <a id="fi47"></a> FI47 | 2 | [`ImageCache.maximumSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L96) | 常规样式处理排除缓存容量及着色器预热。仅在冷启动与复用的可见帧有差异时调查。归因前统一资源、时间、尺寸及输入。 |

## 首帧后的状态

| ID | 输入 | SDK | 判断与对照 |
| --- | --- | --- | --- |
| <a id="fi48"></a> FI48 | 15 | [`TextPosition.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2614) | `A😀한` 中表情后的位置为 UTF-16 码元 3 和 UTF-8 字节 5。核对两端、方向、手柄、所选文字及下一次编辑。见[编辑](flutter-editing.md)。 |
| <a id="fi49"></a> FI49 | 8 | [`SliverGeometry.visible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L807) | 将缓存中的一行移入绘制区域再移出。区分构建、布局、可见、命中与语义集合。比较两个滚动轴、反转交叉方向、被裁剪行和绘制长度为 0 的行。 |
| <a id="fi50"></a> FI50 | 8 | [`FocusNode.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L839) | 两个候选遍历次序相同，按键及方向移动。比较焦点框、次级顺序、按键重复和高亮。移出视图并恢复焦点后检查下一操作。 |
| <a id="fi51"></a> FI51 | 19 | [`Interval.begin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L165) | 将归一时间固定在 0、0.5、1 及各区间边界两侧。加入反转及中断。保留序列权重、路径、弹簧状态及实际绘制帧。 |
| <a id="fi52"></a> FI52 | 34 | [`ScrollController.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L176) | 记录拖动前、中及停止后的绑定位置。区分像素、页面比例、滚轮索引及面板比例。反转轴并检查导航后的恢复。 |
| <a id="fi53"></a> FI53 | 23 | [`RenderBox.size`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L2245) | 布局后在同一已挂接对象上读取约束及尺寸。调整父级尺寸。区分测量缺失与 0，将结果留作独立对照。 |
| <a id="fi54"></a> FI54 | 4 | [`AsyncSnapshot.data`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L244) | 依次进入加载、数据到达、新请求失败和重试。等待时改变语言及路由。比较迟到响应后保留的内容、错误及重试操作。分支选择需要应用实际证据。 |
