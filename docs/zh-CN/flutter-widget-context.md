[English](../en/flutter-widget-context.md) | 简体中文 | [한국어](../ko/flutter-widget-context.md)

# Flutter 内容、无障碍和环境核对

[输入映射](flutter-widget-roles.md) · [状态和事件](flutter-widget-state.md) · [样式和布局](flutter-widget-paint.md) · [内容和环境](flutter-widget-context.md) · [所属类型](flutter-widget-lookup.md)

[dui `4030b7f3f`](https://github.com/de-novo/dui/tree/4030b7f3fc09b2b67aa53529f0a394f6e8d767af) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

选择[输入映射](flutter-widget-roles.md)中的 `check` 及准确的构造函数。计数包括辅助类型。每行是对链接位置提出的一项对照。对同组其他成员只采用相关维度，并按其自身的[默认值](flutter-input-paths.md)与[条件](flutter-predicates.md)处理。这些对照尚未执行。

## 内容

| `check` | 输入 | 示例与位置 | 变化与独立证据 |
| --- | --- | --- | --- |
| <a id="check-slot"></a> `slot` | 646 | [`Ink.new(child)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L158) [`sdk21699.7`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 固定装饰与约束。比较省略子项、尺寸 0和固有尺寸。记录插槽标识、尺寸贡献及绘制顺序。 |
| <a id="check-items"></a> `items` | 132 | [`Row.new(children)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5734) [`sdk38554.9`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 尝试空列表、两个带键子项及逆序。分别记录来源顺序、挂载标识与遍历顺序。 |
| <a id="check-part"></a> `part` | 2 | [`CupertinoTextSelectionToolbarButton.buttonItem(buttonItem)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_selection_toolbar_button.dart#L51) [`sdk05772.2`](../evidence/flutter/3.50.4/widget-inputs/cupertino.tsv) | 先用复制项，再用自定义标签。与显式构造的按钮对比本地化文字、可用动作与回调。 |
| <a id="check-builder"></a> `builder` | 148 | [`ListView.builder(itemBuilder)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1421) [`sdk44726.12`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 设置有限数量与小视口。记录滚动前后的请求索引和返回子项。区分缓存、绘制及从未请求的索引。 |
| <a id="check-payload"></a> `payload` | 4 | [`Draggable.new(data)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L188) [`sdk39337.4`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 给外观相同的子项传入不同标记。跟踪接受类型、传递值及接收端。按实际使用该数据的构建函数检查视觉变化。 |
| <a id="check-content"></a> `content` | 83 | [`Text.new(data)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L508) [`sdk46334.1`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 比较空文本、`A` 和多行混合方向文字。区分原文、文本段、成形后的行与显式语义覆盖。 |
| <a id="check-source"></a> `source` | 30 | [`Image.asset(name)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L711) [`sdk41097.1`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 按两种设备倍率解析本地资源键。记录资源包、选中变体与缺失处理。缺少字节时保留为未解析。 |
| <a id="check-delivery"></a> `delivery` | 10 | [`Autocomplete.new(optionsBuilder)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/autocomplete.dart#L63) [`sdk08818.2`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 发出两次查询，让较早的查询最后完成。包含空结果。比较请求、返回选项、可见选项与最终选择。 |
| <a id="check-decode"></a> `decode` | 43 | [`Image.memory(scale)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L784) [`sdk41123.3`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 固定源像素。在未指定宽度时比较倍率 `1` 与 `2`，再以固定约束重复。记录解码尺寸、固有尺寸及绘制矩形。 |

## 无障碍

| `check` | 输入 | 示例与位置 | 变化与独立证据 |
| --- | --- | --- | --- |
| <a id="check-access"></a> `access` | 280 | [`Semantics.new(label)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7855) [`sdk38812.39`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 在已有标签的子项上添加父级标签。对比合并与显式子节点。记录节点标识、标签、标志、顺序及范围。 |
| <a id="check-accessevent"></a> `accessEvent` | 44 | [`Semantics.new(onTap)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7871) [`sdk38812.55`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 检查可用语义动作。分别发送语义点击与指针点击。对比回调、焦点及后续语义更新。 |
| <a id="check-tip"></a> `tip` | 23 | [`InputChip.new(tooltip)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_chip.dart#L112) [`sdk21999.17`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 使用短消息与长消息。比较悬停、长按及语义可见性。若触发则记录延迟、浮层位置和关闭。 |

## 环境与平台

| `check` | 输入 | 示例与位置 | 变化与独立证据 |
| --- | --- | --- | --- |
| <a id="check-platform"></a> `platform` | 46 | [`AndroidView.new(viewType)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L78) [`sdk43108.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 固定视图类型，以匹配的编解码器改变创建参数。分别记录创建请求、平台确认、实际表面及输入路由。 |
| <a id="check-locale"></a> `locale` | 85 | [`Directionality.new(textDirection)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L180) [`sdk37818.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 在 `ltr` 与 `rtl` 下使用相同文本和方向内边距。记录实际起边、文字顺序和遍历。另行改变区域设置。 |
| <a id="check-system"></a> `system` | 18 | [`Title.new(title)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/title.dart#L18) [`sdk46834.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 只更改标题。跟踪系统请求与目标支持。单独检查应用内文字，无证据时外部表面保持未验证。 |
| <a id="check-environment"></a> `environment` | 33 | [`SafeArea.new(top)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/safe_area.dart#L66) [`sdk43988.3`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 在嵌套安全区中对比顶部间距 `0` 与 `24`。检查已消耗间距、后代媒体数据及最终原点。单独改变键盘边距。 |
| <a id="check-scale"></a> `scale` | 16 | [`Text.new(textScaler)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L523) [`sdk46334.11`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 将继承缩放与显式线性 `1.0`、`2.0` 对照。取两个标称字号。非线性缩放需保存两个结果及换行。 |
| <a id="check-privacy"></a> `privacy` | 13 | [`TextField.new(obscureText)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L274) [`sdk26699.21`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 仅使用合成输入。切换遮蔽并检查可见长度、语义标志和编辑动作。不保存输入内容或猜测平台策略。 |

## 标识、诊断与排除

| `check` | 输入 | 示例与位置 | 变化与独立证据 |
| --- | --- | --- | --- |
| <a id="check-key"></a> `key` | 725 | [`Row.new(key)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5726) [`sdk38554.1`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 用相等和不同的键重建同一子树。记录元素复用、子树状态与重新挂载。另查同级键重复。 |
| <a id="check-cache"></a> `cache` | 65 | [`ListView.new(cacheExtent)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1344) [`sdk44702.15`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 固定视口与偏移，对比 0 和正缓存距离。在固定版本接口下分别统计请求、保留及绘制的子项。 |
| <a id="check-diagnostic"></a> `diagnostic` | 44 | [`Focus.new(debugLabel)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L146) [`sdk40055.14`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 仅修改调试标签。对比诊断输出、绘制与语义。保留构建模式并区分可选浮层与应用内容。 |
| <a id="check-ignore"></a> `ignore` | 7 | [`YearPicker.new(initialDate)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) [`sdk09593.5`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 保持 `selectedDate` 不变并改变弃用参数。预期不会因此改变选择。随后修改有效输入作为阳性对照。 |
