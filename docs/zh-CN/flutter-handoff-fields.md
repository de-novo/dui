[English](../en/flutter-handoff-fields.md) | 简体中文 | [한국어](../ko/flutter-handoff-fields.md)

# Flutter 输入路径选择与列指南

[值路径](flutter-handoffs.md) · [匹配规则](flutter-handoff-fields.md) · [缺失关联](flutter-handoff-limits.md) · [其他操作数](flutter-handoff-operands.md) · [变更追踪](flutter-handoff-cases.md) · [原计数](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

结合[源码键](flutter-record-fields.md)查阅[共享表](flutter-handoffs.md)。`sdk` 标识公开声明，点后数字表示从 `1` 起按声明顺序的形参。`u` 指源码位置，`nu` 为名称标记处额外识别的绑定。短横线表示无记录。比较行和 UTF-16 列前先核对单元。终点不包含在内。

## 每个输入的四个问题

| `inputs` | 问题 | 规则 |
| --- | --- | --- |
| `grade` · `goal` · `path` | 哪个条件或操作数引用了候选值？ | 从可用的最窄分类开始。`cb` 指[先前控制项](flutter-branches.md)，`hs` 指[补充操作数](flutter-handoff-operands.md)。 |
| `earlier` · `earlierGoal` · `earlierPath` | 相同搜索能否到达原 `cb`？ | `strictPrior` 放宽至 `scope`，`prior` 放宽至 `symbol`。内部检查前可能先出现布尔实参。 |
| `invocation` · `invokePath` | 此处能否调用函数值？ | `localCall` 放宽至 `scope`，`call` 放宽至 `symbol`。处理器可能不执行，返回值需另行追踪。 |
| `use` · `action` · `usePath` | 没有条件时在哪里使用值？ | 依次查找移动主体 `use`、辅助名称 `aux`、断言 `guard` 和排除单元 `other`。终点可以是另一个实参。 |
| `widget` · `oldMobile` · `reads` · `links` | 直接证据有多少？ | 记录归属、先前移动计数、符合条件的标识符出现次数及形参自身的传出关联。没有直接读取也可能绑定存储。 |

## 步骤入选标准

每条路径含零个或多个 `hv` 步骤，终点为 `hr` 使用。在 `steps` 中将 `source` 对应到前一步的 `target`。最后 `uses` 的 `source` 也必须相符。`goal` 应出现在 `tests` 中。嵌套表达式的一处引用可对应多个测试。`owner` 为外围声明，`site` 指引用或绑定，`exit` 指接收实参、语句或返回。未标文件的出口位置沿用所在文件。

| 筛选 | 包含 | 局限 |
| --- | --- | --- |
| `plain` | 使用形参、最终局部变量与最终字段。允许构造绑定、字段初始化、最终局部变量初始化及构造实参。所选传递不跨延迟函数边界且不含操作。 | 形参可以被重赋值。 |
| `scope` | 进一步允许非最终字段、嵌套函数、选择、空值回退、显式转换和非空断言。 | 顺序与守卫是否通过仍待确认。 |
| `symbol` | 对其他接收者、存储、赋值、普通调用与返回使用解析后的引用身份。 | 不同调用可共用形参。 |
| `computed` | 允许算术或集合构造等表达式依赖。 | 需重新测量变换后的值。 |
| `helper` · `outside` | 先加入辅助所有者，再放宽至全部 `714` 个单元。 | 与普通移动路径分开。 |

最窄两类接收词法范围内的形参与局部变量。字段必须通过与声明类型一致的隐式或显式 `this`，或接收者类型与所有者匹配的当前 [`State.widget`](flutter-widget-state.md) 读取。`previous` 标识 `didUpdateWidget` 的首个参数。`base` 为声明类型，`context` 为外围类。结合实际实例检查 `receiverType`。`simpleRead` 仅检查该步来源引用。

`mobile` 选择 `699` 个单元。`deferred` 表示跨嵌套函数作用域，包括可能立即运行的闭包。`phase` 采用断言词法包含与名称筛选。`compare` 包含 `hashCode`、`==` 及 `compareTo`。`copy` 包含 `copyWith`、`copyWithDefaults`、`merge`、`applyDefaults`、`lerp`、`lerpFrom` 和 `clone`。`debug` 包含以 `debug`、`_debug`、`toString`、`describeForError` 开头的名称及完整名称 `toDiagnosticsNode`。名称本身无法确定构建模式或可达性。

## 传递保留的信息

| `form` | 关联 | `action` 和 `operations` 的含义 |
| --- | --- | --- |
| `bound` | 14,712 | `11,373` 个字段绑定、`3,127` 个超类参数及 `212` 个重定向。排除形参索引外的 `26` 个扩展类型表示绑定。 |
| `plain` | 57,442 | 传递未标注中间操作。另查赋值顺序。 |
| `selected` | 13,750 | 条件分支、选择结果、空值感知访问或回退选择值。检查其他分支。 |
| `returned` | 8,961 | 使用具名方法或函数的结果。与函数引用分开。 |
| `checked` | 2,818 | 转换或非空断言可能在传递前失败。 |
| `computed` | 25,190 | 其他标注操作表示依赖。比较、算术或容器可改变结果类型。 |

含 `38,200` 个公开及内部形参的声明集共有 `122,873` 条候选关联。`steps` 保留公布路径使用的 `20,152` 条。`uses` 取所选的 `20,650` 个不同终点、全部 `1,496` 个直接函数值调用候选及全部 `429` 次原接收者读取的并集。`receiverSite` 和 `receiverID` 用于定位表达式与可用绑定。`role` 标识访问方式。`outcome` 记录出口判定。`kept` 和 `changed` 允许传递，`site` 无传递动作，其余为排除原因，例如将方法作为值传递的 `tear`。

## 实参身份

对[同一 SDK 单元与覆盖配置](flutter-decisions.md)执行三轮解析。接收者与传递扫描的 `243,747` 个引用位置和角色一致。每轮有 `0` 个错误、`247` 个警告和 `877` 条信息。排除索引所有者之外的 `106` 个引用以及含 `66` 个生成枚举字段和 `47` 个扩展类型引用的 `113` 个种类不符项。将剩余 `243,528` 个与声明匹配后搜索。

从 `179,715` 个实参位置排除 `1,017` 个元数据实参。其余 `178,698` 个中，`163,891` 个直接匹配形参索引，`728` 个匹配局部位置，`10,386` 个指向集合外，`3,693` 个需进一步区分。在 [`arguments.tsv`](../evidence/flutter/3.50.4/handoffs/arguments.tsv) 中将 `callable` 与 `base` 对照，按 `ordinal` 找到形参。`supplied` 为实际传入位置，共 `total` 个，具名 `label` 的顺序可能不同。

| `binding` | 数量 | 处理 |
| --- | --- | --- |
| `ownerBase` | 1,567 | 经基础元素恢复所有者并核对解析后的可调用对象参数位。 |
| `unmatched` | 102 | 无匹配参数位的 `99` 个函数表达式与 `3` 个方法调用。 |
| `noSite` | 2,005 | 形参无稳定名称位置。 |
| `noFormal` | 2 | [引擎入口](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L426)调用函数时缺少解析参数位。另查[另一次调用](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L432)。 |
| `enum` | 16 | 枚举常量实参与普通调用规则分开。 |
| `selected` | 1 | 归属实参前先解析[角色选择](flutter-handoff-cases.md)。 |

## 代表路径选择与复核

各类从合格引用出发。对每个终点符号依次优先原控制匹配、较少的函数边界及源码顺序。反向遍历，依次最小化计算关联、总关联、补充测试、延迟边界、选择与检查、赋值与存储。其余按源码与稳定标识符排序。重读 `56,920` 条路径确认所有连接。独立可达性计算与全部六类条件和两类调用的成员一致。各项检查针对同一份源码，未执行分支。
