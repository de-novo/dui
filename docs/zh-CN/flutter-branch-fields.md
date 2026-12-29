[English](../en/flutter-branch-fields.md) | 简体中文 | [한국어](../ko/flutter-branch-fields.md)

# Flutter 分支表与匹配规则

[分支查询](flutter-branches.md) · [字段指南](flutter-branch-fields.md) · [取值路径](flutter-switches.md) · [有限域用例](flutter-branch-finite.md) · [其他模式](flutter-branch-open.md) · [复核步骤](flutter-branch-runs.md) · [检查](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

按文件编号顺序阅读[表链接](flutter-branches.md)。每个编号文件最多含 `10,000` 行数据。按键跨文件关联。新增 `cp` 和 `ca` 跳过[检查表](flutter-guard-fields.md)中已有的键。短横线表示无记录。源码列采用[固定单元](flutter-record-fields.md)内从 1 开始的 UTF-16 位置，终点不包含在内。

## 控制项

| `kind` | 全部源码中的数量 | 含义 |
| --- | --- | --- |
| `if` · `ifElement` · `select` | 12,573 · 542 · 3,326 | 语句、集合元素、条件表达式。先查[模式](flutter-switches.md)，再判断对象是否为布尔值。 |
| `switch` · `switchValue` | 602 · 651 | 语句与表达式。 |
| `case` · `default` · `valueCase` · `when` | 2,477 · 38 · 1,919 · 5 | 语句标签、表达式分支和模式 `if` 的独立条件。开关守卫归入相应分支。 |
| `and` · `or` · `orNull` · `setNull` | 4,882 · 2,984 · 5,856 · 460 | 记录左操作数。分别在真、假、空、空时求右侧的值。最后一种可通过左侧赋值。 |
| `propertyIf` · `methodIf` · `indexIf` · `elementIf` | 2,391 · 1,820 · 9 · 70 | 显式空感知接收者和空感知集合元素。依照[集合语义](https://dart.dev/language/collections)判断。 |
| `unwrap` · `cast` · `is` · `isNot` | 6,836 · 1,275 · 979 · 141 | 后缀非空断言、显式转换与正反类型检查。前两种可能失败。 |
| `for` · `forElement` · `while` · `do` · `catch` | 878 · 87 · 378 · 3 · 130 | 循环、集合循环和异常处理位置。迭代来源可代替条件。 |
| `returnBool` · `yieldBool` · `argBool` · `localCall` | 3,135 · 1,292 · 49 · 452 | 布尔返回、布尔表达式体、断言中的布尔实参和局部函数直接调用。`yieldBool` 表示箭头函数体。 |

前 `15` 列按[嵌套控制项](flutter-guard-fields.md)读取。原有 `4,098` 行以相同键值重复收录。`mobile` 记录源码范围，`legacy` 标记原有三类语法。`depth` 统计 `enclosing` 中由内到外的 `cb` 与角色对。已核对 `61,442` 对源码包含关系。`fields` 列出操作数中匹配的接收者 ID。

只记录指定的父级语法。`test`、`left`、`right`、`selector`、`arm`、`match` 表示语法位置。经过 `then`、`else`、`yes`、`no`、`value`、`body`、`loop`、`handler` 的路径仍可跨越延迟执行的闭包。`receiver` 和 `invoke` 区分接收者求值与进入调用。级联、集合展开、映射项、隐式操作、短路求值后部、其他布尔参数、副作用与异常出口须检查源码。本表未枚举全部表达式或还原控制流图。

## 查询输入位置

| 列 | 含义 |
| --- | --- |
| `input` · `widget` | 完整[形参键](flutter-input-paths.md)及是否属于组件与关联对象的 `7,526` 个位置。 |
| `mentions` · `branches` · `first` | 不同标识符位置、含该形参的不同操作数以及按 ID 排序的首个控制项。搜索两套表达式表的 `inputs` 列，按 `expression` 关联控制项。 |
| `fields` · `matched` · `receiverSites` | 关联字段数、匹配 ID 以及操作数中不同的匹配位置数。将 `matched` 中的各 ID 关联到控制行的 `fields`。另行确认接收者实例和中间写入。 |
| `via` · `firstVia` · `overlap` | 任一字段匹配的控制项数、首个候选和与直接引用的交集。标记集合外未查字段。 |
| `mobile` · `assertSites` | 对直接和字段候选的并集，分别统计移动单元和断言内部的数量。两组可重叠。 |

## 各路径输入统计

| 直接 | 经字段 | 组件及关联对象输入 | 其他形参 |
| --- | --- | --- | --- |
| 1 | 1 | 382 | — |
| 1 | 0 | 285 | — |
| 0 | 1 | 3,638 | — |
| 0 | 0 | 3,221 | — |
| 1 | — | — | 4,879 |
| 0 | — | — | 11,789 |

`24,194` 个形参中，`5,546` 个有 `11,475` 个不同标识符位置，计入嵌套后有 `13,652` 对控制项关联。`4,365` 个字段 ID 中，`2,148` 个出现在 `5,056` 处。其 `6,477` 对控制项关联按输入展开为 `43,800` 对。仅 `sdk38777.1` 与 [`cb42339`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7594)、`sdk38945.1` 与 [`cb42341`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8136) 两对与直接引用重复。子项键可能来自另一对象。字段相同本身无法证明值流。

有关联候选的位置为 `9,184` 个，移动筛选后为 `9,171` 个。组件子集移除 `sdk43153.3`，由 `4,305` 降至 `4,304`。保留未匹配的 `3,221` 个组件输入，它们可能无条件生效或用于记录范围之外。

## 表达式核对

`50,610` 个操作数与原有 `11,190` 个区间重叠 `5,379` 个。合并后有 `56,421` 个表达式和 `56,454` 个不同原子项。双向查询 `controls.expression`。原 `contexts` 列未含来自嵌套检查之外的 `1,411` 条关联。全部 `95,477` 个标识符位置含无普通目标的 `135` 个结构字段和 `25` 个函数引用。[`cb05900`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L30) 和 [`cb05902`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L37) 中的动态 `index` 查找仍未解析。

对新增的 `1,712` 个阈值联合使用 `atom` 和 `domain`。`ca53208` 同时检查 `int` 和 `double`。按[样本顺序](flutter-guard-runs.md)读取 `708` 行整数和 `1,005` 行双精度数。使用 Dart 独立复核 `9,135` 个比较结果和 `3,402` 对相邻值。`24` 个向外的相邻值不存在。对 `27` 个关系模式使用 `arm` 作相同检查，核对 `189` 个结果及 `54` 对相邻值。先还原此前的分支、守卫和有效范围，再判断哪些比较可达。
