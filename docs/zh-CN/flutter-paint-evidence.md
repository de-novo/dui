[English](../en/flutter-paint-evidence.md) | 简体中文 | [한국어](../ko/flutter-paint-evidence.md)

# Flutter 界面还原依据

[核对取值](flutter-paint-values.md) · [文本行与基线](flutter-paint-text.md) · [编辑与选区](flutter-paint-controls.md) · [界面场景](flutter-paint-cases.md) · [数据表说明](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**先看焦点所在的输入框、插入点和下一行文字的位置。** 空输入框可能一致，光标移到词中时画面却有差异。同样的段落输入在初次绘制和更新时也可能出现差异。存档对照中都有这样的记录。

| 界面现象 | 依据 | 下一步 |
| --- | --- | --- |
| 光标停在开头 | 插入点非零的 80 项对照都有差异。这条路径仅记录 SDK 偏移用于测量。字形也可能不同。 | [`FP01–05`](flutter-paint-cases.md) · [`caret`](../evidence/flutter/3.50.4/paint/caret.tsv) |
| 选区或手柄异常 | 模型可表示高亮与手柄样式。实际显示还取决于选区、触发原因、控件类型及端点位置。 | [`FP06–09`](flutter-paint-cases.md) · [`selectionHandles`](flutter-paint-controls.md) |
| 修改后文字移动 | 新启动时 84 条基线全部一致。更新时只有 72 条一致。保留两种状态及恢复原值的状态。 | [`FP10–12`](flutter-paint-cases.md) · [`strut`](../evidence/flutter/3.50.4/paint/strut.tsv) |
| 弹窗、滑块、阴影或图层有差异 | 先查可用空间、滚动轴、正抬升高度或合成上下文。即使有 Flutter 依据，更早的对照失败也可能使该值保持未支持。 | [`FP13–17`](flutter-paint-cases.md) · [`pv2589–2601`](flutter-paint-values.md) |

## 哪些对照被采用

[模型](flutter-model.md)将 Flutter 输入关联到 200 个属性。[`properties`](../evidence/flutter/3.50.4/paint/properties.tsv) 按 GPUI 采用的依据统计具体样例。[`cells`](../evidence/flutter/3.50.4/paint/cells.tsv) 保留完整取值键。3,435 个具体样例中有 3,271 个受支持，其余 164 个另列。另有 200 个 `unresolved` 记录用于缺值占位。这里统计共享渲染器的样例，无法推算 Flutter 界面的还原比例。

| 采用的来源 | 样例 | 局限 |
| --- | --- | --- |
| `browser` | 2,702 | 通用值的已有对照。这些键均没有完全对应的 Flutter 记录。 |
| `flutter · direct` | 28 | 记录显示在指定条件下画面一致且移除该值会产生变化。 |
| `flutter · equivalent` | 402 | 复用已验证的画面。核对原始参照、解析值和删除对照。 |
| `otherHost` | 139 | 106 个没有 Flutter 记录。其余 33 个中 Flutter 直接对照 3 个，复用 29 个，无可见影响 1 个。 |
| `unproved` | 154 | 前置断言失败 47 个，无宿主记录 96 个，无合格结果 9 个，图像核对未通过 2 个。 |
| `placeholder` | 10 | 背景模糊、阴影偏移、模糊、扩展与边框宽度的百分比长度。 |

采用 Flutter 的 430 个样例涉及 24 个属性。在 `caretColor=color`、`caretWidth=length:dp` 和 `scrollbarPlacement=left` 上，其他宿主在 Flutter 直接记录之前满足了条件。`blendMode=plus` 同时有直接对照（`ph001`）和前置断言失败（`pv2589`），汇总状态仍为未支持。[`host`](../evidence/flutter/3.50.4/paint/host.tsv) 保留全部 509 个键的 520 条记录，其中 483 个键属于上述 200 个属性。剩余 26 个涉及 `pixelSnapping` 和 `scrollbarThickness`。找到来源路径之前将其与 Flutter 样式输入分开统计。

<a id="other-starts"></a>

## 哪些输入可能影响该属性

在 [dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3) 从 [`properties`](../evidence/flutter/3.50.4/ui/properties.tsv) 和 [`receivers`](../evidence/flutter/3.50.4/ui/receivers.tsv) 或[构造查询](flutter-widget-roles.md#lookup)开始。7,526 处中经字段或读取器有候选属性的为 2,405 处，经嵌套成员的为 327 处。重合 129 处，并集 2,603 处。其余 4,923 处含键、事件、内容、语义与其他依赖。先核查[界面影响](flutter-screen-effects.md)。

| `link` | 属性 | `positive` | `mixed` | `onlyNeg` |
| --- | --- | --- | --- | --- |
| receiver | 73 | 53 | 16 | 4 |
| member | 8 | 3 | 4 | 1 |
| both | 110 | 94 | 16 | 0 |
| separate | 9 | 7 | 2 | 0 |
| Σ | 200 | 157 | 38 | 5 |

每个登记键的 `joins` 统计匹配字段与读取器对。`plain` 是 `storage` 的子集。排除 `ignored` 同名对。组合对象用 `expanded` 查路径数，再[检查每个成员](flutter-bundle-fields.md)。`leaves` 是传入路径数，`parents` 列出其根。首次关联有 2,034 个接收键。120 个组合根的 8,712 条候选路径指向 703 个成员键。两集合共享 22 个键。3,740 个键中 1,025 个在两次查询之外。为其他来源保留它们。

每个属性的 `inputs` 和 `viaMember` 按路径计算不同位置。减去 `overlap` 得 `either`。`missing` 统计并集中没有直接传参的位置。[绘制列](flutter-paint-fields.md)描述独立归档样例。正例可能来自其他生产者。核查具体值时需实际状态、单位、层、写入者和可见结果。

| 其他起点 | 属性 | 单独对照 |
| --- | --- | --- |
| [`fr2595`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L106) · [`fr2598`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/placeholder_span.dart#L45) | `verticalAlign` | 嵌入已知基线与高度的子项。对照默认底部、居中及提供文字基线的基线对齐。省略[所需基线](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L82)作调试对照。核查行和子项原点。 |
| [`fr0295`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1505) · [`fr0296`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1545) | `strokeLineJoin` · `strokeMiterlimit` | 固定大于 0 的笔宽画一个锐角。比较尖角、斜角与圆角。尖角限制从默认 4 改为 0 并检查端部。归因前先核查描边覆盖。 |
| [`fr0302`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2920) | `fillRule` | 使用同向嵌套轮廓。比较默认非零环绕与奇偶填充的中心像素，再反转内轮廓。独立验证裁剪。 |
| [`fr2666`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L710) | `textFillColor` · `textStrokeColor` · `textStrokeWidth` | 同一字形的前景在填充和描边间切换。笔宽从 1 改为 3。记录内部、边缘和基线。另查[颜色冲突](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L511)。同一接收者还能以其他形式影响 `color`。 |
| [`fr3537`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L75) · [`fr3695`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L419) | `initialScrollOffsetX` · `initialScrollOffsetY` | 在范围内逐轴比较默认 0、初始 40 和原存 80。改变[偏移保留](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L100)并更换控制器。跟踪型检查实际最后发生更新的关联位置。逐轴记录可见条目与首次命中。 |

## 优先调查项

对有未支持样例的 43 个属性，核对[登记规则可写出的值形式](flutter-paint-values.md)。164 个未支持样例中有 31 个符合 15 个属性的直接写入形式。先看完全没有受支持具体样例的 5 个属性的 7 个形式，仅在目标界面能到达该值时纳入。其余 133 个保留给间接路径、继承、令牌、单位或其他来源检查。

[原始测量和判定规则](flutter-paint-fields.md)分别保留版本。这里只静态复核已有文件，未执行应用或渲染器。下一版本、两个查看器、设备输入和真实应用流程仍为 `unverified`。后续演示不能代替这些对照。
