[English](../en/flutter-guard-fields.md) | 简体中文 | [한국어](../ko/flutter-guard-fields.md)

# Flutter 条件表与解读规则

[检查位置查询](flutter-guards.md) · [列与规则](flutter-guard-fields.md) · [对照用例](flutter-guard-runs.md) · [重新抛出](flutter-rethrows.md) · [构造检查](flutter-predicates.md)

[dui `1620d9deb`](https://github.com/de-novo/dui/tree/1620d9deb64b0aa56e2f20b23b3c8529b5359647) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`sites.tsv`](../evidence/flutter/3.50.4/guards/sites.tsv) · [`nested.tsv`](../evidence/flutter/3.50.4/guards/nested.tsv) · [`expressions.tsv`](../evidence/flutter/3.50.4/guards/expressions.tsv) · [`atoms.tsv`](../evidence/flutter/3.50.4/guards/atoms.tsv) · [`numbers.tsv`](../evidence/flutter/3.50.4/guards/numbers.tsv)

使用[源码单元键](flutter-record-fields.md)。`u442:890C11` 表示单元、行及 UTF-16 列。结束位置不含在内。简写端点沿用当前单元。短横线表示此阶段无值或未解析。标识限本版使用。相同源码顺序包含检查之外的表达式，编号可不连续。

## 检查位置

| `sites.tsv` | 解释 |
| --- | --- |
| `siteID` · `constructorSite` · `priorControl` | 每处一个 `gx`。精确匹配原有 `gc`、`FC`、`FT` 及 `FH` 键。 |
| `owner` · `name` · `form` · `mobile` | 最近记录声明。快照 ID 使用[声明](flutter-records.md)中的形式，其他保留分析器类型和位置。`1` 仅表示文件属于所选集合。 |
| `site` · `stop` · `kind` · `node` · `type` | 源码区间、操作及 AST 节点。类型属于断言条件或被抛出的表达式。重新抛出没有新操作数。 |
| `scope` · `closures` · `localFunctions` | `assert` 与 `nested` 区分是否还在外层断言内。抛出用 `inside` 或 `other`。分别统计到达所属声明前跨越的匿名与局部函数数。 |
| `condition` · `message` · `inner` | 根条件、可选消息位置与归属最近断言的控制项。消息内错误有自己的触发条件。 |
| `context` | 由外到内列出类型和位置，若有则带条件、模式、参数目标或捕获类型。`guard` 指外层断言，`closure` 标记可能改变执行时机的边界。 |
| `previous` | 保留外层块先前的断言和单出口条件分支。`?` 后是真、假两臂，以 `/` 分开。`pass` 表示未记录单一出口。循环退出及局部返回需按所在作用域判断。 |
| `localInputs` · `contextInputs` · `throwingTargets` | 操作数或外层测试引用的[形参键](flutter-input-paths.md)，以及抛出表达式内部已知目标。单独跟踪较早退出。嵌套回调可以捕获参数并延后执行。 |

`2261` 处记录了先前检查或简单退出。`535` 处跨匿名函数，`33` 处跨局部函数，两者有交集。词法路径可能涉及循环、延迟工作、异常处理与先前失败。判定必要或充分条件前须查引用代码。

## 嵌套决定与操作数

| 表 | 解释 |
| --- | --- |
| `nested.tsv` · `branchID` · `owner` · `kind` · `site` · `stop` | `1980` 个断言内 `4098` 个嵌套操作。包括局部调用、布尔参数、返回及短路。`yieldBool` 是表达式函数体的布尔结果。 |
| `expression` · `first` · `second` · `pattern` · `detail` · `target` | 测试或检查操作数、分支或成员位置、模式或循环来源、类型或开关位置及解析目标。局部调用可指函数名，实参可指形参名位置。 |
| `assertions` · `closures` · `locals` · `function` | 由近及远列出，含已解析的局部函数绑定。与 `localCall` 的 `target` 对照。参数或分支存在不足以确定调用。 |
| `expressions.tsv` · `role` · `contexts` | `11190` 个不同源码区间。先计 `5811` 个根断言，再计 `1723` 个外围或先前测试及 `3656` 个其他嵌套表达式。链接复用同一 `cp`。 |
| `shape` · `atoms` | `v1` 是有序列表中首个 `ca`。遵循 `not`、短路 `all` 和 `any`、`coalesce` 及条件 `select`。延迟调用保留为整体。同一位置可在多个外层表达式重现。 |
| `inputs` · `parameters` · `targets` · `local` | 标识符解析所得形参键、其他参数位置、SDK 目标与局部绑定。集合可能包含嵌套函数体及类型名。 |
| `record` · `call` · `external` · `unresolved` · `writes` | 结构字段、无普通 ID 的函数调用、其他目标、未分类标识符和写入或更新引用的位置。跳过的闭包中的写入可能永不发生。 |
| `atoms.tsv` · `family` · `operator` | `11501` 个比较或操作数区间。`lt`、`le`、`eq`、`ne`、`ge` 及 `gt` 保留操作数顺序。`value` 可为辅助调用或非布尔接收值。`is` 和 `isNot` 保留类型测试。 |
| `first` · `second` · `testedType` · `dispatch` | 分别读两侧形式、静态类型、常量或引用和区间。`member` 仅保留名称。复杂值需结合源码求值。`dispatch` 为找到的 SDK 运算目标。 |

组合遵循 [Dart 求值顺序](https://dart.dev/language/operators)。[数值及其他示例](flutter-guard-runs.md)说明对照选择。隐式转换、副作用、分派与异步完成分开处理。
