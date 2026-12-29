[English](../en/flutter-branches.md) | 简体中文 | [한국어](../ko/flutter-branches.md)

# Flutter 源码分支及输入

[跨调用追踪输入](flutter-handoffs.md)并[对照原接收者](flutter-handoff-cases.md)。

[分支查询](flutter-branches.md) · [字段指南](flutter-branch-fields.md) · [取值路径](flutter-switches.md) · [有限域用例](flutter-branch-finite.md) · [其他模式](flutter-branch-open.md) · [复核步骤](flutter-branch-runs.md) · [检查](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**先跟踪值，再确定状态。** 为 [`ListTile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L975) 指定对齐可跳过两次主题回退值读取。即使指定 `titleHeight`，高度仍会影响所选规则。仅凭所选规则无法确认实际绘制位置。

1. 在[输入表](../evidence/flutter/3.50.4/branches/inputs.tsv)中查找 `sdk22468.36` 等完整[形参键](flutter-input-paths.md)。这里没有直接引用 `titleAlignment`。关联字段 `sdk22541` 出现在 [`cb17160`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L975) 和 [`cb17161`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L975) 中。
2. 从内到外读取两个 `orNull` 区间。只有组件和条目主题的值都缺失时，[`cb17162`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L977) 才能依据 `useMaterial3` 选择。将对齐结果追踪到 [`cb17071`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L137)。对于 `titleHeight`，[`cb17074`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L153) 的条件为严格大于 `72.0`。
3. 分别改变三个候选输入。单独检查 [`cb17080`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L430) 中 `isThreeLine` 与 `subtitle` 的前置约束。[复核](flutter-branch-runs.md)时记录布局后的实际高度和子项偏移。

## 查询入口

| 表 | 行 | 文件 | 用途 |
| --- | --- | --- | --- |
| `controls` | 56,240 | [`01`](../evidence/flutter/3.50.4/branches/controls-01.tsv) · [`02`](../evidence/flutter/3.50.4/branches/controls-02.tsv) · [`03`](../evidence/flutter/3.50.4/branches/controls-03.tsv) · [`04`](../evidence/flutter/3.50.4/branches/controls-04.tsv) · [`05`](../evidence/flutter/3.50.4/branches/controls-05.tsv) · [`06`](../evidence/flutter/3.50.4/branches/controls-06.tsv) | 按声明或位置查找 `cb`。 |
| `expressions` | 45,231 | [`01`](../evidence/flutter/3.50.4/branches/expressions-01.tsv) · [`02`](../evidence/flutter/3.50.4/branches/expressions-02.tsv) · [`03`](../evidence/flutter/3.50.4/branches/expressions-03.tsv) · [`04`](../evidence/flutter/3.50.4/branches/expressions-04.tsv) · [`05`](../evidence/flutter/3.50.4/branches/expressions-05.tsv) | [检查表](flutter-guard-fields.md)之外的新增 `cp` 区间。 |
| `atoms` | 44,953 | [`01`](../evidence/flutter/3.50.4/branches/atoms-01.tsv) · [`02`](../evidence/flutter/3.50.4/branches/atoms-02.tsv) · [`03`](../evidence/flutter/3.50.4/branches/atoms-03.tsv) · [`04`](../evidence/flutter/3.50.4/branches/atoms-04.tsv) · [`05`](../evidence/flutter/3.50.4/branches/atoms-05.tsv) | 新增 `ca` 操作数与比较。 |
| `inputs` | 24,194 | [`inputs.tsv`](../evidence/flutter/3.50.4/branches/inputs.tsv) | 直接匹配和通过[字段](flutter-widget-roles.md)的候选。 |
| `numbers` | 1,713 | [`numbers.tsv`](../evidence/flutter/3.50.4/branches/numbers.tsv) | 新增数值对照。 |
| `selectors` | 1,301 | [`selectors.tsv`](../evidence/flutter/3.50.4/branches/selectors.tsv) | 所有 `switch` 和模式 `if` 的匹配对象。 |
| `arms` | 4,482 | [`arms.tsv`](../evidence/flutter/3.50.4/branches/arms.tsv) | 模式、守卫与主体顺序。 |
| `choices` | 4,091 | [`choices.tsv`](../evidence/flutter/3.50.4/branches/choices.tsv) | 有限域的[候选路径](flutter-switches.md)。 |
| `variants` | 362 | [`variants.tsv`](../evidence/flutter/3.50.4/branches/variants.tsv) | [原表](flutter-input-defaults.md)之外的常量。 |
| `relations` | 27 | [`relations.tsv`](../evidence/flutter/3.50.4/branches/relations.tsv) | 按源码顺序排列的关系模式。 |

## 计数范围的变化

按外围声明、位置、种类、对象表达式和重复次数核对了原有的 `21,755` 处。包括 `12,573` 个普通 `if` 语句、`3,326` 个条件表达式和 `5,856` 处 `??`。扩展表新增 `34,485` 处。操作数、分支、嵌套条件和局部调用分别计数。不能用这些数相乘估计画面数、状态转换或覆盖率。

固定的 `714` 个单元中，`618` 个单元涉及 `12,075` 个声明。其中 `5,813` 个具有公开源码 ID。[移动文件筛选](flutter-mobile-scope.md)保留 `610` 个单元中的 `56,110` 处，包含原集合的 `21,710` 处。筛选外 `130` 处仅用于核对数量。文件范围无法确认实际执行分支的操作系统。

按照 [Dart 分支语义](https://dart.dev/language/branches)和[操作符顺序](https://dart.dev/language/operators)阅读固定版源码。[字段指南](flutter-branch-fields.md)列出识别的语法和排除项。以上均为静态分析。未运行构建、应用代码或目标测试，具体结果均为 `unverified`。
