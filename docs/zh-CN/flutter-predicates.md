[English](../en/flutter-predicates.md) | 简体中文 | [한국어](../ko/flutter-predicates.md)

# Flutter 构造条件查询

[SDK 全部检查及构造函数外的失败](flutter-guards.md)

[范围及分类](flutter-checks.md) · [参数查询](flutter-input-paths.md) · [分析示例](flutter-guard-cases.md) · [抛出](flutter-throws.md) · [其他目标](flutter-predicate-targets.md)

[dui `5a20e454c`](https://github.com/de-novo/dui/tree/5a20e454c22275e0b3a0af574a71961f485670fc) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

给定输入后核查调用类型、局部测试是否通过以及结果能否到达相关分支。再独立检查影响、转换与绘制。对照值依据 SDK 源码。本次研究未运行应用、引擎、模拟器或仿真器。

## 查找具体判断

1. 在[路径表](../evidence/flutter/3.50.4/constructor-links.tsv)中查找[输入位置](flutter-input-paths.md)的键。已知构造名或源码位置则从[位置表](../evidence/flutter/3.50.4/constructor-sites.tsv)开始。使用完整 ID。一个输入可能到达多项检查。
2. 在[条件表](../evidence/flutter/3.50.4/constructor-predicates.tsv)中查 `FC`，打开下方相应章节。复查同一所有者的其他位置。显式抛出查 [`FT`](flutter-throws.md)，清单外到达的构造查 [`FH`](flutter-predicate-targets.md)。这些引用补充[场景索引](flutter-scenario-index.md)，保留原计数。
3. 构造用例时保留声明、类型、省略及可空性。以开启断言的普通非常量调用对照。[Dart 断言](https://dart.dev/language/error-handling#assert)可关闭并跳过表达式求值。分开考虑常量求值、[构建模式](https://docs.flutter.dev/testing/build-modes)及辅助或平台调用。关闭断言后仍可发生普通抛出。

| 章节 | 类别 | 形式 | 位置 |
| --- | --- | --- | --- |
| [零及符号](flutter-predicate-zero.md) | `positive`, `nonnegative` | 144 | 319 |
| [界限及有限性](flutter-predicate-bounds.md) | `bound`, `finite` | 75 | 108 |
| [关系及索引](flutter-predicate-pairs.md) | `relation`, `index` | 57 | 77 |
| [数量与结构](flutter-predicate-collection.md) | `count`, `geometry` | 43 | 67 |
| [时间及文本](flutter-predicate-time.md) | `date`, `text` | 51 | 62 |
| [互斥输入](flutter-predicate-exclusive.md) | `choice` | 71 | 106 |
| [输入依赖](flutter-predicate-required.md) | `needs` | 59 | 89 |
| [模式及类型](flutter-predicate-modes.md) | `mode` | 55 | 98 |
| [状态及诊断](flutter-predicate-lifecycle.md) | `lifetime`, `debug`, `helper` | 59 | 72 |
| Σ | — | 614 | 998 |

## 核对一个输入的两条路径

在 `docs/evidence/flutter/3.50.4` 中执行以下查询，只读取随附的文本文件。

```sh
awk -F '\t' '$1 == "sdk11727.18" {print $5, $7, $8}' constructor-links.tsv
```

```text
local FC210 u237:1856C8
forward FH12 u237:1083C8
```

`DropdownButtonFormField.itemHeight` 在构造时检查取值并转发给后续构建器。对照空值、47 及 48 逻辑像素。开启断言时 47 在第一项失败。合法高度也要等构建器运行才可到达第二项。分开记录项目数、保留的选择及实际几何。

## 解读用例

| 符号 | 含义 |
| --- | --- |
| `x,y,z,w` · `A,B,C` | 按显示顺序表示输入。大写字母为相应类型的不同示例值。集合示例可表示键、值、数量或输入列指定的投影。 |
| `P` · `Ø` · `T` · `F` · `p` | 非空、空、真、假及非空输入数。符号串按输入顺序。判定回调的布尔值表示返回结果。省略始终单独判断。 |
| `∨` · `∧` · `¬` · `⇒` · `⇔` | 或、且、非、蕴含及等价。逻辑摘要给出求值完成时局部成功要求。短路与异常按源码顺序。 |
| `/` · `↑` · `∅` | 分别表示不同示例、求值中抛出及该侧无常规结果。不可达状态、不支持值或辅助失败可能仅用于内部边界对照。 |
| `local` · `source` · `derived` · `set` | 局部条件、固定版本来源值、派生输入或联合互斥选项集。使用数字示例前核查解析类型。 |
| `branch` · `nested` · `helper` · `throw` | 检查外围分支、外层断言、被调验证器或显式抛出。非空回调本身不能证明调用。 |
| `state` · `effect` | 检查生命周期状态或正常时恒真返回的断言。与关闭断言时的副作用对照。 |

解读标签只突出每个条件的一项重点。复核并行约束、前置分支及[值来源](flutter-input-defaults.md)。通过一行无法保证其余构造行为。拒绝值描述局部对照，也可能更早被拦截。例如 `FC574` 仅在[弹簧切换](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_simulation.dart#L59)计算时间时要求有限。其他分支可用无穷值。

## 表间核对

SDK 和分析器版本见上。按相同的条件显示分组，再按组对照所引用的形参名、顺序及解析类型。5 组仅声明顺序不同，5 组有可空性或泛型参数等类型差异。同一显示也可能解析到不同符号。始终按位置关联。

- 用 `control` 在首表查 `chapter`、`family`、`reading`、首个所有者 `first`、位置数量 `sites`、`siteIDs` 及对照值。`members` 列出主题互斥选项。打开 `flutter-<chapter>.md`。
- `siteID` 指一次出现。`owner`、`location` 使用[来源键](flutter-record-fields.md)。`phase` 区分初始化、语句、嵌套断言、闭包及断言内外抛出。`depth` 统计嵌套函数。`enclosing` 给出包围公开抛出的断言。输入列表仅覆盖断言。
- `input` 和 `siteID` 每对保留一条证据路径。1,518 个位置上的 1,919 对中，1,497 对使用局部形参引用，304 对经转发，118 对需表达式依赖。依次优先局部引用、不含表达式边的最短路径及剩余最短路径。`endpoint` 是按原始声明类型列出的接收形参。`path` 逐个列出 `steps` 中的关系、来源位置及下一形参。闭包中的引用有调用条件。

未关联形参的位置仍可检查字段、上下文及派生值。无局部位置的构造仍可转发输入。在相关源码路径、宿主观测、模型、绘制及独立对照均核查前，[缺失证据](flutter-next.md)仍待解决。
