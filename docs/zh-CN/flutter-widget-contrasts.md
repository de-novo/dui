[English](../en/flutter-widget-contrasts.md) | 简体中文 | [한국어](../ko/flutter-widget-contrasts.md)

# Flutter 直接调用样本中缺少的组件参数组合

[场景](flutter-widget-runs.md) · [全部位置](../evidence/flutter/3.50.4/contrasts/axes.tsv) · [对照值](../evidence/flutter/3.50.4/contrasts/pairs.tsv) · [输入检查](flutter-widget-roles.md)

先看 `TextFormField.maxLines`。样本省略 147 次，传入 `null` 2 次，没有指定行数。判断高度或滚动之前，先比较第二行。

[dui `f45cfbbd0`](https://github.com/de-novo/dui/tree/f45cfbbd0b40964e1c117914a456e1a94e89741a) · Flutter `3.50.4` · Dart `3.14.4` · analyzer `14.8.0` · [#2033](https://github.com/de-novo/dui/issues/2033)

## 解读缺少的组合

将 `input` 连接到[形式参数](flutter-input-paths.md)，`case` 连接到[条目](../evidence/flutter/3.50.4/ui/entries.tsv)，位置连接到[源文件](../evidence/flutter/3.50.4/sources.tsv)。区分具体的命名构造函数。组件及相关类型的 696 个公开构造函数共有 7,526 个位置。框架作用域 `WC45295` 没有公开调用。只统计测试、示例和 SDK 的直接调用表达式。表达式求值后可能是 null。

| `missing` | 位置 | 缺少的对照 |
| --- | --- | --- |
| `V` | 2,052 | 缺少字面量 null 之外的表达式。每次都省略的有 1,990 个，10 个没有直接调用的构造函数有 60 个，只传入 null 的有 2 个。 |
| `O` | 189 | 缺少省略示例的可选参数。每次都传入的有 149 个，未调用构造函数中有 40 个。不得省略必选参数。 |
| `N` | 4,979 | 可传入 null 字面量的 5,065 个位置中有 86 个已有该样本。单独比较 null，包括缺少该样本的 45 个必选位置。后续断言仍可能拒绝调用。 |
| `T` | 7 | 为单选控件的必选值代入实际泛型。结合该类型和所属组检查可空性。 |
| `-` | 1,954 | 所有适用参数形式都已出现。求值、可达性和画面结果仍未验证。 |

字母可以重叠。691 个构造函数共 5,572 个位置需要对照。含 `V` 或 `O` 的 2,201 个位置涉及 557 个构造函数和 66 项检查。另有 3,364 个仅需 `N`，7 个需要 `T`。对照值文件为 2,201 个位置各提出两个输入。保留 `givenAt`、`omittedAt` 和原[调用记录](flutter-widget-runs.md)作为对照。`given` 包含 `nulls`。

## 对照只传入 null 的两个位置

**`lineLimit` · [`sdk26851.27`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L139-L207)** — 固定宽度、焦点和字体。将 `expands`、`obscureText` 设为 false，`minLines` 设为 null，输入三行短文本。对照省略（1）、显式 1、2 和 `null`。每次编辑后记录可见行、光标、滚动偏移与输入框边界。将字号放大到两倍后重复。`expands` 为 true 时两个行数限制都必须为 null。启用遮盖时最大行数必须是 1。仅将 0 和最小值超过最大值用于断言检查。

**`collapse` · [`sdk39258.10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L576-L604)** — 省略 8 次，显式 null 3 次。确认后滑动删除带键的三行中的中间行。null 会跳过大小调整控制器，在移动结束后调用删除回调。对照省略（300 ms）、显式 300 ms 和 100 ms。移动结束、调整中途及完成时记录行大小、下一行位置和回调顺序。在回调中移除项目。拒绝删除时不应进入此路径。

## 准备没有直接调用的 10 个构造函数

先提供 20 个必选位置，再从其余 40 个中逐一选择可选位置。为控制器和键分配各自合法的所属对象。

| 案例 | 初始状态 → 改动 → 检查 |
| --- | --- |
| [`WC02406`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/adaptive_text_selection_toolbar.dart#L147-L161) · [`WC08281`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart#L157-L173) | 对[可选内容](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L302-L342)先收起选区，再选择范围。复制需要范围，全选取决于内容。Material 要求提供 `onShare` 但允许 null。在 Android 上选中范围且回调非空时，共享会出现在全选之前。iOS 不显示。Cupertino 内部传入 null。检查锚点及实际按钮操作。 |
| [`WC42736`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L1897-L1907) | 在嵌套浮层中显示门户。该构造函数指向根层。移动内层后隐藏门户。与最近浮层对照裁剪、层叠和下一次触摸。 |
| [`WC45704`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L501-L522) | 设最大宽度 100、间距 8、宽高比 1。宽度 216 和 217 时列数为 2 和 3，单元格宽度为 104 和 67。对照首次换行和下一次触摸。布局后不要再将每格限制为 100。 |
| [`WC45924`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_prototype_extent_list.dart#L143-L160) | 固定子项，将原型高度从 24 改为 48。比较所有可见行和滚动范围。放大文字原型后重复。 |
| [`WC45663` · `WC45672`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L625-L670) | 对相同 3 个项目交替使用 24 和 48 的长度。在偏移 23、24、25 处比较构建器与列表。保留键并重排，单独记录构建器的索引回调。 |
| [`WC38428`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4515-L4538) | 保留可见子项的操作。修改属性标签，再分别测试排除子项和阻断操作。分别检查语义节点、操作传递和保持不变的绘制。 |
| [`WC41560`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L588-L598) | 切换带焦点子项的可见性。[保持分支](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L709-L717)保留空间并启用语义和交互。分别测量绘制、触摸响应和焦点。与常规替换条带对照。 |
| [`WC25094`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search.dart#L154-L162) | 使用具体的搜索委托，固定查询和建议。分别修改字段样式与装饰主题。同时传入两者会触发断言。将搜索操作、提示和建议选择与系统键盘输出分开核对。 |

## 区分默认值和对照值

`sampleA` 和 `sampleB` 是对照设计值。各自构造合法的上层树。分开记录 `declaration` 和[省略行为](flutter-omitted-inputs.md)。180 对输入需要先查看 `conditions` 再配置相邻值。检查形式参数和接收字段两端的[分支](../evidence/flutter/3.50.4/branches/inputs.tsv)。同名无法证明路径。

| 输入 | 对照方法 |
| --- | --- |
| `enum` · `binary` | 213 个枚举输入要检查所属 51 个类型的所有公开[变体](../evidence/flutter/3.50.4/variants.tsv)，保留弃用信息。两个建议值只是起点。尽可能在启用及禁用状态下重复布尔值对照。 |
| `measure` · `extent` · `range` | 几何用逻辑像素，时间和比例标明单位。[滑块](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L253-L262)取值 0.5，最大值为 1，副轨道保持在同一范围内。[滚轮](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L603-L611)透视下界 0 无效，0.01 有效。[缩放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L134-L142)最小值为有限正数，最大值不低于最小值，摩擦系数为正。 |
| `pair` · `count` · `date` | 确保相邻限制、子项数量和语义数量有效。以 2024 年为中心并固定时区。无效组合与画面对照分开。 |
| `identity` · `owner` · `callback` | 重建时比较复用和替换。不要同时挂载同一个全局键两次。遵守回调返回类型，统计调用次数，比较后续可用操作。仅影响控制流程时无需像素变化。 |
| `state` · `paint` · `text` · `slot` | 先固定主题和字号。逐项改变局部输入、浅色到深色主题、文字缩放。未专门改变时固定方向、本地资源和目标平台。检查输入前、交互中、稳定后和重置后。 |

表中保留忽略项、诊断、桌面和不可用的宿主路径。`protocol` 和 `scenario` 相对于当前语言目录。后续将官方宿主观测与独立平台基准对照，再分别验证模型转换、布局和各渲染器。本次没有运行宿主。支持判定保持不变。
