[English](../en/flutter-handoff-cases.md) | 简体中文 | [한국어](../ko/flutter-handoff-cases.md)

# Flutter 跨 API 边界的值验证用例

[值路径](flutter-handoffs.md) · [匹配规则](flutter-handoff-fields.md) · [缺失关联](flutter-handoff-limits.md) · [其他操作数](flutter-handoff-operands.md) · [变更追踪](flutter-handoff-cases.md) · [原计数](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

以下为源码预期。宿主、模型和帧结果均为 `unverified`。除身份变更测试外保持父级与键一致。记录初始输入、接收对象、选择的实参、事件时间、回调实参与返回值、下次父级输入及帧后语义与几何。将[官方宿主记录](flutter-host-evidence.md)与[组件用例](flutter-widget-runs.md)独立保存。

## 开关拖动与父级响应

在 Material 路径以非空处理器开始。对 `sdk26086.2`，`hs18703` 标记传给内部构造入口的布尔值。[拖动结束检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L886)在 `hs18722` 将 `hs18721` 与当前输入比较。取该时刻的控制器位置。单独的指针坐标无法确定该位置。

| `position.value` | `hs18721` | 初始 `false` 时的请求 | 初始 `true` 时的请求 |
| --- | --- | --- | --- |
| `0.49999999999999994` | `false` | 无 | `false` |
| `0.5` | `true` | `true` | 无 |
| `0.5000000000000001` | `true` | `true` | 无 |

三行来自 [`hs18721`](../evidence/flutter/3.50.4/handoffs/numbers.tsv)。手势跳过样本时记录实测位置。数值核验不能算作实测手势。每次请求分别让父级接受、拒绝或推迟一帧传值。更新时比较 [`cb22971`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L753) 中的 `hr104752` 与 `hr104754`。前者读取原组件。新身份或父级未重建可能跳过此比较。换空处理器重复，分发前检查 [`cb22984`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L786)。

## 启用条件与回调结果

| 路径 | 逐项改变 | 待验证差异 |
| --- | --- | --- |
| `sdk11950.2` · [`cb10396`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L242) | `ElevatedButton` 分别设置无回调、仅点击、仅长按或都有。从初始状态分别点按及长按。 | 任一回调均可启用按钮。分别查[两个绑定](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L556)、[启用语义](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L594)与 [`cb15565`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L892)。仅长按时无短按回调。 |
| `sdk45980.12` · [`cb53624`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L719) | 为 `TreeSliver` 构建可见子项。先关闭再开启 `addSemanticIndexes`。对一次构建的一个索引记录[回调调用](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L720)。 | 关闭时跳过调用，开启时该路径到达 `hr232926`。区分未调用与返回空值。 |
| [`cb53625`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L721) | 开启索引，返回 `null`、`0` 和 `2`。将 `semanticIndexOffset` 固定为 `3`。 | 依次查无新增包装、索引为 `3` 和 `5` 的 [`IndexedSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L722)。另查最终合并的语义树。 |

## 单列变换及范围

**`CupertinoActivityIndicator`。** 保持父约束宽松。给 `sdk02357.4` 传 `0`、`4`、`8`。[正半径断言](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L41)启用时拒绝零。对可接受样本，`hv005191` 将[正方形边长](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L122)算为 `8` 和 `16`。分别观测宽度、高度和绘制器半径。[`cb30002`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L124) 使用派生宽度。改用比正方形更小的父级复查最终约束。

**`DropdownButtonFormField`。** 将[按钮光标与选项光标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1935)设为不同值。沿 `sdk11727.36` 从 `hv036998` 到 `hv040395` 追踪 `15` 步。打开菜单，悬停在一个已启用的选项上，再禁用它。检查选项的 `hr072663` 与 [`cb15734`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L1381)。仅将选项光标改为空值，记录按状态解析的回退。关闭重开，核对新路由身份。仅凭触摸不能推断鼠标光标。

## 一个实参与 34 个候选处理分支

[`cb37586`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L164) 在[传入节点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L201)之前选择函数值。分析器将实参与 `_noCheckRequired` 的形参关联。无条件使用该声明会遗漏角色选择。用 `arm` 将 [`semantics.tsv`](../evidence/flutter/3.50.4/handoffs/semantics.tsv) 关联到[选择用例](flutter-switches.md)。将 `value` 与 `role`、`site` 与选定的 `handler` 和 `name` 对照。`34` 个分支指向 `23` 个不同的处理器。

| 角色路径 | 数量 | 检查 |
| --- | --- | --- |
| [`_noCheckRequired`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L213) | 7 | 分别取一般条件合格和违反[一般条件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L616)的节点。两者都通过角色步骤。 |
| [`_unimplemented`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L210) | 5 | `dragHandle`、`spinButton`、`comboBox`、`tooltip` 和 `hotKey` 在此路径返回缺少检查的错误。 |
| [`_noLiveRegion`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L483) | 2 | 对 `alert` 与 `status` 改变实时区域标志。置位会导致角色错误。 |
| [单独处理器](flutter-semantics.md) | 20 | 将有效节点与角色特有违规对比。归因于一般错误前先查选中的处理器。 |

角色检查成功后才会进入[一般检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L207)。[更新路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L4216)在断言内调用检查。关闭断言时不能据此证明系统播报或辅助动作。将它们作为单独的未观测结果保留。
