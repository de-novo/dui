[English](../en/flutter-guards.md) | 简体中文 | [한국어](../ko/flutter-guards.md)

# Flutter SDK 全部检查位置

[全部源码分支与值路径](flutter-branches.md)

[检查位置查询](flutter-guards.md) · [列与规则](flutter-guard-fields.md) · [对照用例](flutter-guard-runs.md) · [重新抛出](flutter-rethrows.md) · [构造检查](flutter-predicates.md)

[dui `1620d9deb`](https://github.com/de-novo/dui/tree/1620d9deb64b0aa56e2f20b23b3c8529b5359647) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`sites.tsv`](../evidence/flutter/3.50.4/guards/sites.tsv) · [`nested.tsv`](../evidence/flutter/3.50.4/guards/nested.tsv) · [`expressions.tsv`](../evidence/flutter/3.50.4/guards/expressions.tsv) · [`atoms.tsv`](../evidence/flutter/3.50.4/guards/atoms.tsv) · [`numbers.tsv`](../evidence/flutter/3.50.4/guards/numbers.tsv)

从可能首次阻止目标操作的检查开始。[构造函数](flutter-predicates.md)接受输入后，布局、绘制、交互或平台响应仍可能有后续检查。记录覆盖固定版框架及 `dart:ui` 的显式语法。源码路径是候选。本分析未运行应用、组件测试套件、构建或目标运行时。

## 查找失败路径

1. 按 `owner` 或精确单元及位置在 `sites.tsv` 中查找[声明](flutter-records.md)。用[输入](flutter-input-paths.md)完整键查询 `expressions.tsv` 和 `sites.tsv`。仅出现在诊断文本的值可能与决定无关。
2. 核查模式、先前退出与外层分支。通过 `inner` 在 `nested.tsv` 查找断言内部决定。用 `condition` 或 `expression` 匹配 `expressions.tsv` 的组合方式。在 `atoms.tsv` 保留操作数顺序。
3. 单项标量比较查 `numbers.tsv`。判定整条路径前恢复其他操作数、可空性、输入默认值和父约束。对照[官方宿主](flutter-host.md)，再单独审查[转换](flutter-conversion.md)和[绘制](flutter-model.md)。

## 核对全部位置

| 所属声明分组 | `assert` | `throw` | `rethrow` | 合计 |
| --- | --- | --- | --- | --- |
| 公开构造表 | 998 | 59 | 0 | 1057 |
| 已关联的其他构造目标 | 24 | 1 | 0 | 25 |
| 其余快照声明 | 2421 | 325 | 3 | 2749 |
| 其他源码声明 | 2368 | 233 | 6 | 2607 |
| Σ | 5811 | 618 | 9 | 6438 |

关联[原有表](../evidence/flutter/3.50.4/constructor-sites.tsv)的 `1082` 个位置，增加 `5356` 个位置。所有行对应 `486` 个源码单元内 `3557` 个所属声明。总计上一行含其他构造函数内 `156` 处。快照成员资格描述读取范围。[移动文件选择](flutter-mobile-scope.md)保留 `5799` 个断言、`611` 个抛出与 `9` 个重新抛出。其余 `19` 处保留用于对账。

`5811` 个断言中 `1022` 个为初始化项，`4789` 个为语句。`120` 个本身嵌套于其他断言。`618` 个抛出中断言内 `257` 个、外 `361` 个。`9` 个重新抛出中内 `1` 个、外 `8` 个。祖先遍历穿过局部函数。在最近函数停止会遗漏[框约束](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L552)和[分片几何](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L865)的外层断言。

## 独立核对

- 用[固定的分析输入](flutter-decisions.md)复查 `714` 个单元。原有 `6429` 处的所属声明、种类、位置与静态操作数类型均匹配，所有断言条件显示也一致。分析报告 `0` 个错误、`247` 个警告及 `877` 条信息。重复遍历使用同一官方分析器，无独立运行观测。
- `2162` 个形参位置上的 `2648` 组输入与断言配对和原有 `directChecks` 一致。计入周围表达式后引用位置达 `2262` 个，加入抛出值内部引用后为 `2272` 个。引用可能只是说明失败。
- 复核 `20` 个无普通目标的标识符位置。按接收类型，含[文本边界](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L1721)在内的 `18` 处是具名[记录字段](https://dart.dev/language/records)。两处是[绘制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L252)和[重建](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5527)的可空函数调用。保留实际位置，不虚构 SDK ID。

隐式异常、仅以返回值表示的失败、原生内部及间接效果需要单独证据。[断言设置](https://dart.dev/language/error-handling#assert)会影响内部代码是否求值。位于断言外无法证明发布模式可达。辅助函数的调用也可能都在断言内。
