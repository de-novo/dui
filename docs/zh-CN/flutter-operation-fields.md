[English](../en/flutter-operation-fields.md) | 简体中文 | [한국어](../ko/flutter-operation-fields.md)

# Flutter 操作证据

[判定](flutter-decisions.md) · [数据表](flutter-records.md) · [实例](flutter-operation-cases.md) · [接收者核查](flutter-dispatch.md)

[dui `12230dda1`](https://github.com/de-novo/dui/tree/12230dda123f3ebab94d0bd520b225773e4e7368) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

将[操作文件](../evidence/flutter/3.50.4/operations/widgets-03.tsv)与相应的[源码记录](../evidence/flutter/3.50.4/declarations/widgets-03.tsv)对读。匹配前三列和 `inventory`。各引用单独保留，含访问器另一侧的记录。横线表示本次调查未匹配或不适用。

## 重建证据

1. 使用[引用分析](flutter-consumers.md)和 [SDK 库对照](flutter-declarations.md)。在内存中映射 Dart SDK 原生包装后，597,580 条引用按序一致，10,142 个重写结果也一致。714 个单元产生 877 条信息和 247 个警告，其中 222 个涉及内部注解，25 个涉及文档导入。此次对照无错误。未构建 Flutter。
2. 按相关种类分开正文、断言和声明。读取范围的 11,537 个断言引用包含 186 个 ID 的 1,593 个类型引用，不能改计为正文读取。按基础元素和侧别核对[重写对](flutter-dispatch.md)，保留范围内 9,115 个唯一对。
3. 各形参沿分析器给出的重定向、父构造形参或初始化字段追踪。重定向中命名参数按标签，位置参数按序号匹配。保留所有中间 ID。正文引用记录所在声明、最近表达式用途及词法条件。另查接收者上级契约。
4. 先选声明和绑定目标，后选上级契约候选。组内优先非诊断契约、较少绑定及较短上级路径。随后依次优先嵌套闭包外、回调调用、已知阶段、`build` 或 `dirty` 以外阶段、存储或写入或操作或测试、传参、有条件位置。相同则按原始源码位置文本及扫描顺序选择。代表引用用于查询。重现前另查其他用法及提前退出。

## 证据字段

使用 `sdk` ID 或[文件位置](flutter-record-fields.md)。`>` 分隔连续声明。位置可以指向 47,664 项之外的内部目标。

| 字段 | 读取方式 |
| --- | --- |
| `role` · `shape` | [首要判定](flutter-decisions.md)与分析器的声明或正文形式。`field`、`super`、`explicit` 描述形参。`empty` 是空块。`declaration` 仍可有初始化。`abstract` 和 `external` 要查实现。 |
| `flags` | 直接元数据 `deprecated`、`protected` 或 `forTesting`，可执行元素 `static`，无导出证据 `unexposed` 和接收者匹配 `registry`。标记可重叠。 |
| `contract` · `contractPath` | 直接或继承的[操作](../evidence/flutter/3.50.4/contracts.tsv)及到根的最短证据。重写可以提前返回或改变行为。 |
| `bound` · `redirected` | 即使未使用也记录后续全部形参和字段位置。`1` 表示首步为工厂重定向。 |
| `limit` · `via` · `chain` | 下表首个限制、所选路径以及原始 ID 至 `site` 使用声明的链。上级路径需要合适的接收者。 |
| `consumer` · `site` · `use` | 所在声明、使用位置及记录的操作。核查确切接收者、调用、运算符、更新或构造。 |
| `action` | `callValue` 调用可调用值。`operation` 包含调用、运算符和构造。其他区分 `test`、`argument`、`store`、`write`、局部 `bind`、成员或索引 `access`、`output` 及其余 `read`。 |
| `expression` · `point` · `destination` | 最近能识别的表达式语境和位置。解析目标可以是参数、赋值目标或经此值访问的成员。缺项可能为局部、外部或未解析。 |
| `transfer` | 存储或传参时，`expression` 标记未遇跟踪变换的读取，`inside` 标记其他操作或外层表达式。两者均无法证明值相等。 |

| 语境 | 读取方式 |
| --- | --- |
| `closure` · `conditions` | 嵌套函数表达式及外围控制表达式，按从近到远排列。条件范围记为 `kind@unit:lineCcolumn..lineCcolumn`，末位不计。使用点可能就是条件本身。 |
| `atPhase` · `phasePath` | 消费方所在方法及契约链。构建时声明的闭包可能很久后执行。 |
| `allContexts` | 列出直接或经形参使用中的全部已识别外围阶段。不含候选接收者匹配。仅有上级契约时可有 `atPhase` 而无直接语境。 |
| `outbound` · `sampleOut` | 本声明内调用或写入的契约，包含嵌套函数。一个目标和位置用 `@` 分隔。核查目标自身契约。 |
| `outClosure` · `outConditions` | 该外呼实例的闭包及外围条件。正文其他位置的调用不能证明依赖特定输入。 |

`test`、`then`、`else` 和 `case` 指测试及分支。`yes` 和 `no` 指条件表达式分支。`switch` 和 `switchValue` 标识分支依据。`loop` 与 `do` 保留循环条件。`lhs` 及 `rhs` 表示 `&&`、`||` 和 `??` 两侧。要求右侧执行前先核对左值。重查之前的返回、循环、异常路径、惰性构建器和异步回调。记录范围并非完整路径条件。

## 保留运行结论的首要原因

有选中路径时，按顺序到 `caller` 取首个匹配项。无路径时先查前两项范围，再按 `contract` 至 `noCaller` 选取。其他证据保留在独立字段。

| `limit` | 总数 | `unclassified` | 判定 |
| --- | --- | --- | --- |
| `outOfRoots` | 201 | 136 | 所选移动文件集之外 |
| `namespace` | 2670 | 0 | 类型或别名。查具体使用 |
| `runtimeType` | 3434 | 3406 | 上级引用。核对实际接收者和侧别 |
| `diagnostic` | 259 | 198 | 选中诊断用途。查普通消费方 |
| `closure` | 1088 | 575 | 核查闭包是否执行以及时间 |
| `condition` | 14624 | 7745 | 核对控制表达式及选定分支 |
| `formal` | 3917 | 972 | 核对形参绑定、省略和后续覆盖 |
| `handler` | 173 | 171 | 核查传递、参数、效果与取消 |
| `write` | 435 | 350 | 查结果值及后续读取 |
| `destination` | 4753 | 3058 | 核查接收表达式和最终值 |
| `caller` | 3026 | 2069 | 选入口，记录输入和实际结果 |
| `contract` | 20 | 19 | 检查实现和可能的外部调用 |
| `outside` | 1812 | 848 | 示例或测试有引用。核对断言 |
| `assert` | 108 | 90 | 单独检查断言模式 |
| `supplied` | 25 | 7 | 有传参或初始化。查消费处 |
| `definition` | 1014 | 1003 | 此步只有定义或正文。查调用方 |
| `noCaller` | 10105 | 51 | 无前述原因。核查外部消费方及未用值 |
| Σ | 47664 | 20698 | — |

最后四项也保留实际 SDK 引用，含绑定目标的断言及传参。排除前先查[其他调用集合](flutter-extra-callers.md)。
