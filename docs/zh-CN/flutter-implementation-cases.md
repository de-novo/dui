[English](../en/flutter-implementation-cases.md) | 简体中文 | [한국어](../ko/flutter-implementation-cases.md)

# Flutter 接收者与调用用例

[定位实现](flutter-implementations.md) · [读表](flutter-implementation-fields.md) · [形参变化](flutter-implementation-types.md) · [未读取](flutter-implementation-unread.md) · [外部重写](flutter-implementation-samples.md) · [输入效果对照](flutter-implementation-effects.md) · [接收者用例](flutter-implementation-cases.md) · [值传递](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

以下均为建议检查。分开保留独立[官方宿主观测](flutter-host-evidence.md)、映射后的模型事实与绘制结果。记录 SDK 版本、断言模式、目标平台、接收者身份、入口方法、形参序号、事件顺序和错误。固定父级几何、文字缩放器、区域设置、主题和时钟。逐次只改变一项输入。

## 存储字段与可调用获取器

按 `input` 和 `relation` 筛选 [`storage.tsv`](../evidence/flutter/3.50.4/implementations/storage.tsv)。下表前两行共享字段 `sdk41703` 和 `u605:232C67` 处的[抽象获取器读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L232)。只比较这两个标识可将条片实参错误绑定到盒回调。

| 输入 | 接收者与路径 | 对照与观测 |
| --- | --- | --- |
| `sdk41709.2` | [`LayoutBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L381) · `ir079239` · `im32910` → `im32908` | 保持键，将宽度从 `320` 改到 `480`。记录调用时的 `BoxConstraints`、选中子树和布局后子项尺寸。排除此接收者的 `ir093937`。 |
| `sdk45885.2` | [`SliverLayoutBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_layout_builder.dart#L29) · `ir093937` · `im37070` → `im37068` | 固定交叉轴宽度，改变滚动偏移。记录 `SliverConstraints`、剩余绘制范围与返回条片几何。排除 `ir079239`。 |
| `sdk43220.2` | [`PreferredSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L3048) · `ir086153` · `im02291` → `im34859` | 保持子项不变。分别改变偏好高度、顶部内边距和 `Scaffold.primary`。记录报告尺寸、父级上限与实际子项矩形。 |

## 声明可空而执行需要的限制值

对 `ScrollPositionWithSingleContext` 从 `sdk33083.4` 追踪至 `ir088849`。在 `ic07087` 中比较 `im05971` 与 `im05893`。两个 `clamp` 位置在类型层面均接受空值。[选中主体](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L962)检查该值后再把调整后的目标传给[上级方法](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport_offset.dart#L229)。使用已连接且范围确定为 `0` 至 `100` 的有效位置，从 `50` 开始请求 `150`。

| 输入 | 源码预期 | 独立核对 |
| --- | --- | --- |
| 省略或 `true` | 选中实现默认为真，传入 `100`。 | 还需检查下限以下与两个精确边界。 |
| `false` | 原样传入 `150`。 | 分别记录请求偏移与物理修正后的值。 |
| `null` | 启用断言时断言失败。否则先到非空断言，尚未转发。 | 核查本次尝试没有有效请求到达下一方法。 |
| `duration` | 空值与零选择跳转。正时长选择动画，未给曲线时回退到 `Curves.ease`。 | 固定目标，记录开始、中间、完成与稳定后的偏移。 |

## 指针事件与缺失成员对照

对[两个命中测试接收者](flutter-implementations.md)固定指针位置并记录宿主的实际命中路径。对照[盒方法](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L3161)、[条片方法](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1887)与[上级声明](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3977)。空方法不会取消路径的其他项。核对时拒绝不匹配的测试项。分别记录消费与重绘。

| 接收者 | 抽象结果 | 需区分的成员 |
| --- | --- | --- |
| [`_WidgetInputBorderMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material_state.dart#L498) | 7 | `copyWith` · `paint` · `isOutline` · `scale` · `getOuterPath` · `getInnerPath` · `dimensions` |
| [`_WidgetOutlinedBorderMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L708) | 5 | `copyWith` · `scale` · `getOuterPath` · `getInnerPath` · `paint` |
| [`_WidgetMouseCursorMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L476) | 1 | `debugDescription` |
| [`_MulticastCanvas`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L107) | 6 | `restoreToCount` · `getTransform` · `clipRSuperellipse` · `getLocalClipBounds` · `getDestinationClipBounds` · `drawRSuperellipse` |

前三个接收者先解析状态属性，再查返回对象或空值。直接调用缺失成员会进入[抛错的回退处理](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L1042)。检查器画布[委托上级类处理](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L331)。报告操作成功前需取得调用记录与实际结果。所有这些结果均为 `unverified`。
