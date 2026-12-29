[English](../en/flutter-scroll.md) | 简体中文 | [한국어](../ko/flutter-scroll.md)

# Flutter 滚动与 Sliver 几何

使用[布局基准](flutter-layout.md)与 [W24–W31](flutter-widget-scenarios.md)。Sliver 分别报告滚动推进、下一子项定位、绘制、命中与缓存范围。初始截图相同也可能掩盖差异。下列预期从源码推导，运行结果尚未验证。

## 可区分路径的用例

[`SliverFillRemaining`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_fill.dart#L272) 默认 `hasScrollBody = true`、`fillOverscroll = false`。纵向视口内使用长度固定为 200 且不吸顶的前置 Sliver，后接可滚动子项，不重叠。视口为 600 逻辑单位。比较静止与滚动 100 后的值。

| ID | 滚动 | 前置范围 | 前项布局 | 剩余绘制 | Flutter 子项范围 | DUI 固定输入 |
| --- | --- | --- | --- | --- | --- | --- |
| G11 | 0 | 200 | 200 | 400 | 400 | 400 <a id="case-g11"></a> |
| G12 | 100 | 200 | 100 | 500 | 500 | 400 <a id="case-g12"></a> |

- [视口顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L810)独立累计前置滚动与布局范围。[可滚动分支](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L126)使用剩余绘制范围并补偿负重叠。范围为正且无重叠时即提供子项的紧主轴尺寸。屏幕外范围为零且缓存为正另有分支。
- [规则](../../rules/input/native-surroundings.v1.json)指定 `viewportMainAxisExtent` 与 `precedingScrollExtent`。[验证适配器](../../crates/dui-native-map/examples/bridge/around/scroll/viewport.rs)将两值交给 [Rust 计算](../../crates/dui-native-map/src/placement/viewport/slivers.rs)。可滚动结果采用 `max(0, viewport − before)`。G12 改变剩余绘制范围而两项输入不变。
- 这表明源码层的信息缺口。要确认产品实测差异，需检查实际输入、胜出模型声明和最终共享边界。`hasScrollBody = false` 时将[子项固有尺寸](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L191)与余量比较，另测[越界分支](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L262)。模型最小值仍受子项自身尺寸影响。

## Sliver 契约

[约束输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L197) 12 个全部必需。核对[归一化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L467)与[调试验证](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L508)。排除 NaN。区分有符号重叠与越界滚动偏移。

| `SliverConstraints` | 含义与条件 |
| --- | --- |
| `axisDirection`, `crossAxisDirection` | 双轴须垂直，记录两轴方向符号。 |
| `growthDirection`, `userScrollDirection` | 区分序列增长与用户滚动方向。 |
| `scrollOffset`, `precedingScrollExtent` | 非负局部偏移与前序 Sliver 的总滚动范围。 |
| `overlap`, `remainingPaintExtent` | 有符号重叠和非负剩余绘制范围。 |
| `crossAxisExtent`, `viewportMainAxisExtent` | 非负交叉轴可用尺寸和完整主轴视口。 |
| `remainingCacheExtent`, `cacheOrigin` | 缓存范围非负，原点为零或负数。 |

[几何输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L646) 12 个均可选。核对[自身条件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L864)及[与传入范围的关系](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1411)。

| `SliverGeometry` | 含义与条件 |
| --- | --- |
| `scrollExtent`, `maxPaintExtent`, `maxScrollObstructionExtent` | 默认 0。分开总滚动贡献、最大绘制及固定遮挡。 |
| `paintOrigin`, `paintExtent` | 两者默认 0。范围非负，在精度容差内不越过最大绘制。原点与范围之和不超过剩余绘制。 |
| `layoutExtent`, `hitTestExtent` | 各自回退至绘制范围。两者非负。布局不能超过绘制。 |
| `cacheExtent` | 取给定非负值，否则用实际布局范围。 |
| `visible`, `hasVisualOverflow` | 可见性默认取决于正绘制范围，溢出默认假。其他层遮挡另计。 |
| `crossAxisExtent`, `scrollOffsetCorrection` | 两者可缺失。已提供的校正不能为 0。记录校正过程再采用最终偏移。 |

## 视口与委托分支

| 类型 | 取值 |
| --- | --- |
| `painting.AxisDirection` | `up`, `right`, `down`, `left` |
| `rendering.GrowthDirection` | `forward`, `reverse` |
| `rendering.ScrollDirection` | `idle`, `forward`, `reverse` |
| `rendering.SliverPaintOrder` | `firstIsTop`, `lastIsTop` |
| `widgets.ScrollViewKeyboardDismissBehavior` | `manual`, `onDrag` |

1. [`ScrollView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L129) 默认为纵向、正向且不收缩包裹。显式主滚动视图不能同时指定控制器。收缩包裹排斥中心键。锚点须在 `[0, 1]` 内。指定语义子项数须非负。记录实际[控制器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L72)和各个[位置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L189)，包括恢复的偏移。
2. [`Viewport`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/viewport.dart#L56) 需要偏移，默认 `down`、锚点 0、`firstIsTop` 和 `Clip.hardEdge`。区分[绝对缓存距离与视口倍数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L42)。核对生效的[默认值 250](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L289)及旧缓存参数。缓存预算无法确定构建的精确子项数。
3. [`ListView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1307) 的相应构造函数中，`itemExtent`、`itemExtentBuilder` 和 `prototypeItem` 至多提供一个。都缺失时核对实际子项测量及估计。[显式列表与构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L353)可添加保活包装、重绘边界与语义索引。默认列表启用这 3 项。包装、缓存或保留的条目未必可见。
4. [`ListView.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1567) 使用条目与分隔符构建器。`findItemIndexCallback` 按条目计数，已弃用的 `findChildIndexCallback` 按含分隔符的子项计数。二者互斥。重排后检查键到索引映射，两种索引与语义索引分开。
5. [固定网格数量](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L392)与[最大单元范围](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L502)是两种策略。数量或最大值与子项宽高比须为正，间距与显式主轴长度须非负。从交叉轴可用范围扣除项间距。显式主轴长度优先于宽高比。

## 边界核对

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| G13 | 固定项长 40，偏移 80，视口 100，无内边距或分隔符。 | 项数足够时索引 2、3 完全可见，4 可见 20。比较 80 两侧并记录实际缓存索引。 <a id="case-g13"></a> |
| G14 | 分隔列表数量为 0、1 和 4。移动逻辑条目 2 到开头。 | 委托槽位应为 0、1、7。移动前条目 2 为子槽位 4。最后一个列表默认语义数仍为 4。 <a id="case-g14"></a> |
| G15 | 网格宽 320，数量 3，交叉轴间距 10，比率 2，主间距 8。再给主轴长度 60。 | 单元宽 100、高 50、行步距 58。显式高度后步距 68。固定尺寸反转交叉轴顺序。 <a id="case-g15"></a> |
| G16 | 最大长度 100，间距 10，尝试交叉长度 219、220 和 221。 | 固定版本按长度除以 110 向上取整且至少 1。预期 2、2、3。长度 220 时计算单元宽 105，与名义最大值核对。 <a id="case-g16"></a> |
| G17 | 视口 400、比例 0.75 的 `SliverFillViewport` 切换端部内边距。 | 条目长度 300。有内边距时两端各 50，否则 0。检查小数页与[恢复](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L119)。 <a id="case-g17"></a> |
| G18 | 标题最小 56、最大 152，局部偏移 0、48 和 120，无拉伸或吸附。 | 将简单收缩高度 152、104 和 56 与[实际标题几何](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L386)核对。吸顶与浮动复测，另记遮挡。 <a id="case-g18"></a> |
| G19 | 绘制 40 时尝试布局 41，再给校正 0。另给有效非零校正。 | 逐一核对调试失败。真实校正需先验证[提前返回与新布局轮次](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L843)，再接受结果。 <a id="case-g19"></a> |
| G20 | 从偏移 0 滚到 100，用相同存储键销毁并重建，再更换键。 | 记录[已存位置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L97)、保留策略、连接和范围限制。无保存状态并更换初始值后复测。 <a id="case-g20"></a> |

G16 保留冲突证据。[API 说明](https://api.flutter.dev/flutter/rendering/SliverGridDelegateWithMaxCrossAxisExtent/maxCrossAxisExtent.html)标明上限，而[固定版本计算](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L502)在非零间距下产生反例。记录两者并采集真实宿主单元，不强制截断比较值以符合说明。

逐轮保留源组件、委托、轴、位置、子项键、真实构建范围、可见区域与时间。比较[固定和可变长度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fixed_extent_list.dart#L68)及[实测子项列表](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_list.dart#L40)。组合方式见[官方 Sliver 指南](https://docs.flutter.dev/ui/layout/scrolling/slivers)。未观察的子项、平台物理行为、校正或中间帧保持未确认。
