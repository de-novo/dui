[English](../en/flutter-handoffs.md) | 简体中文 | [한국어](../ko/flutter-handoffs.md)

# Flutter 跨调用与接收者的值

[值路径](flutter-handoffs.md) · [匹配规则](flutter-handoff-fields.md) · [缺失关联](flutter-handoff-limits.md) · [其他操作数](flutter-handoff-operands.md) · [变更追踪](flutter-handoff-cases.md) · [原计数](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**未匹配分支的输入仍可能生效。** 以 [`Switch.onChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L109) 为例。公开组件将回调传给另一组件。接收者在判断能否变更时读取它。事件还可引起调用。父级决定请求值是否成为下一次输入。

1. 在 `inputs-02` 查找 `sdk26086.3`。之前[直接与首个字段搜索](flutter-branch-fields.md)的移动匹配为 `0`。按顺序读取 `path`，最后一项为使用位置。
2. 经 `hv057781` 到 `sdk26146`。[内部调用](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L638)的 `hv057868` 将该字段关联至 `u330:683C5`。随后 `hv057902` 将其存入 `u330:714C29`。逐步核对所有者。
3. `hr104782` 指向检查当前组件的 [`cb22984`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L786)。`invokePath` 结束于[拖动路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L887)的 `hr104883`。[一般变更处理](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L902)是另一处使用。代表路径无法证明执行了哪个事件。

## 共享表

| 表 | 行 | 文件 | 用途 |
| --- | --- | --- | --- |
| `inputs` | 24,194 | [`01`](../evidence/flutter/3.50.4/handoffs/inputs-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/inputs-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/inputs-03.tsv) | 每个[公开形参](flutter-input-paths.md)一行。 |
| `steps` | 20,152 | [`01`](../evidence/flutter/3.50.4/handoffs/steps-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/steps-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/steps-03.tsv) | 所选路径中不同的 `hv` 关联。 |
| `uses` | 21,903 | [`01`](../evidence/flutter/3.50.4/handoffs/uses-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/uses-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/uses-03.tsv) | 按 `hr` 记录路径终点、调用及原接收者。 |
| `operands` | 43,713 | [`01`](../evidence/flutter/3.50.4/handoffs/operands-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/operands-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/operands-03.tsv) · [`04`](../evidence/flutter/3.50.4/handoffs/operands-04.tsv) · [`05`](../evidence/flutter/3.50.4/handoffs/operands-05.tsv) | 按 `hs` 记录补充检查和操作数。 |
| `arguments` | 3,693 | [`arguments.tsv`](../evidence/flutter/3.50.4/handoffs/arguments.tsv) | 附具体位置的[实参绑定例外](flutter-handoff-fields.md)。 |
| `semantics` | 34 | [`semantics.tsv`](../evidence/flutter/3.50.4/handoffs/semantics.tsv) | [`cb37586`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L164) 选择的角色检查。 |
| `comparisons` | 862 | [`comparisons.tsv`](../evidence/flutter/3.50.4/handoffs/comparisons.tsv) | 先前原子集合之外的二元比较。 |
| `numbers` | 194 | [`numbers.tsv`](../evidence/flutter/3.50.4/handoffs/numbers.tsv) | [其他阈值](flutter-handoff-operands.md)。 |

## 逐级扩大范围后的首条路径

每个位置只计一次。组件列包含七个[关联所有者](flutter-widget-roles.md)。最后一列是组件列中此前没有移动匹配的子集。使用计数前先阅读[匹配规则](flutter-handoff-fields.md)。

| `grade` | 全部 | 组件 | 此前无移动匹配 | 分类依据 |
| --- | --- | --- | --- | --- |
| `plain` | 8,458 | 4,242 | 1,371 | 限定接收者，所选传递无变换。 |
| `scope` | 1,602 | 932 | 651 | 相同接收者检查下放宽至条件传递、延迟引用或非最终字段。 |
| `symbol` | 5,304 | 1,821 | 733 | 允许其他接收者、调用、返回和赋值。 |
| `computed` | 352 | 25 | 18 | 需要派生值。 |
| `helper` | 2,628 | 85 | 58 | 包含比较、复制或诊断辅助代码。 |
| `outside` | 48 | 4 | 4 | 需要移动集合外的单元。 |
| `none` | 5,802 | 417 | 387 | [未找到合格的条件或操作数路径](flutter-handoff-limits.md)。 |
| 合计 | 24,194 | 7,526 | 3,222 | 此前未匹配的 `3,221` 个组件输入加一个仅在移动范围外匹配的输入。 |

另有 `2,755` 个组件位置在纳入计算值或辅助代码前即可找到路径。先检查其中 `1,371` 个。同一字段可在另一实例读取，回调可能未被调用，前置检查也能阻止路径。任何一行都无法证明产品功能、宿主观测或帧变化。
