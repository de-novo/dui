[English](../en/flutter-registry-fields.md) | 简体中文 | [한국어](../ko/flutter-registry-fields.md)

# Flutter 登记数据表与关联规则

[登记输入](flutter-registry.md) · [读写](flutter-registry-access.md) · [字段路径](flutter-registry-storage.md) · [类型变化](flutter-registry-values.md) · [模型写入](flutter-registry-writes.md) · [对照步骤](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

按制表符分隔 UTF-8 文本。首行是列名。单独的 `-` 表示无记录，`0` 表示数量或假值。分列后再读取 JSON 单元格，保留键和位串的前导 0。ID 列表用逗号分隔。类型显示中可能有嵌套逗号，不可如此拆分。

## 选择入口键

| 文件 | 行数 | 查询及检查 |
| --- | --- | --- |
| [`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) | 3,740 | 查 `path` 或 `fr`。末尾的计数是同名、到达字段、到达取值器读取输入的参数数及可选属性数。集合有重叠。 |
| [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv) | 4,051 | 用 `fr` 和 `access` 关联。`chosen=1` 对应 `target`，`write` 对应 `writer`。把 `interface` 和 `selected` 连到[成员表](flutter-implementation-fields.md)。 |
| [`style`](../evidence/flutter/3.50.4/registry/style.tsv) | 1,672 | 按声明 `id` 反查。独立写入端可与选中成员同名。保留原[选取规则](flutter-style-gaps.md)。 |
| [`constructors-01`](../evidence/flutter/3.50.4/registry/constructors-01.tsv) · [`constructors-02`](../evidence/flutter/3.50.4/registry/constructors-02.tsv) | 12,968 | 跨两张表查 `input`。与[参数位置](flutter-input-paths.md)核对 `omission` 和 `defaultID`。`fields` 与后续发现的 `additional` 分列。 |
| [`comparisons`](../evidence/flutter/3.50.4/registry/comparisons.tsv) | 7,363 | 每个 `input` 和 `fr` 对一个 `fs`。先看 `spelling`、`owners` 和 `match`，再比较类型。`field` 给出最直接的存储等级。 |
| [`reads`](../evidence/flutter/3.50.4/registry/reads.tsv) | 2,420 | 按 `fs` 关联取值器内的读取。多个参数可以共享 `read`。分别核对接收者、分支、时机和执行。 |
| [`storage-01`](../evidence/flutter/3.50.4/registry/storage-01.tsv) · [`storage-02`](../evidence/flutter/3.50.4/registry/storage-02.tsv) | 14,295 | 按 `input` 和 `field` 关联。`steps` 是选定的有序路径，`prior` 保留早期路径。`direct` 和 `through` 是候选接收者 ID。 |
| [`steps-01`](../evidence/flutter/3.50.4/registry/steps-01.tsv) · [`steps-02`](../evidence/flutter/3.50.4/registry/steps-02.tsv) · [`steps-03`](../evidence/flutter/3.50.4/registry/steps-03.tsv) | 18,428 | 按顺序查 `rx`。`target` 必须是下一个 `source` 或最终字段。`previous` 表示对应的[传递关系](flutter-handoff-fields.md)，包含原选取范围以外的 ID。 |
| [`expressions`](../evidence/flutter/3.50.4/registry/expressions.tsv) | 3,869 | 按 `rx` 与 `ordinal` 关联。核对标识符位置、外层 `closures` 和由内向外的操作。操作数与最终表达式的类型可能不同。 |
| [`outside`](../evidence/flutter/3.50.4/registry/outside.tsv) · [`more-sources`](../evidence/flutter/3.50.4/registry/more-sources.tsv) | 65 + 5 | 在所列外部或表示参数处停止，保留位置、依赖版本和文件哈希。 |

## 从接收者到属性

| 文件 | 行数 | 查询及检查 |
| --- | --- | --- |
| [`definitions`](../evidence/flutter/3.50.4/registry/definitions.tsv) | 366 | 用 `fromID` 找到 `fr`、`source`、规则选项和 `noEffect` 值。 |
| [`writes`](../evidence/flutter/3.50.4/registry/writes.tsv) | 640 | 查看 `write` 的 `case`。仅对选中的情况将 `override` 应用于 `base`。`single` 用定义选项。分开记录 `skip` 字段和被跳过的分支。 |
| [`lookups`](../evidence/flutter/3.50.4/registry/lookups.tsv) | 485 | 按 `case` 和 JSON 字符串 `lookup` 查找。解码前移除 `value:`，保留类型。 |
| [`readers`](../evidence/flutter/3.50.4/registry/readers.tsv) | 57 | 在 [`dui-native-map/src`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src) 下查 `dispatch`。`platforms` 列出定义表中使用该类型的平台。 |
| [`destinations`](../evidence/flutter/3.50.4/registry/destinations.tsv) | 8,474 | 同时读取 `fr` 和 `property`，把 `primary`、`mirror`、`also` 列表关联到写入项。按同一组合反查全部可能来源。 |
| [`gaps`](../evidence/flutter/3.50.4/registry/gaps.tsv) | 905 | 按 `fr` 关联 `reason`、`needs` 及已有的 `companion` 或 `separate` 决策。 |

[`entries`](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native.v1.json)、[`platforms/0`](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native-inputs/flutter.v1.json) 下的数组和有序写入位置从 0 开始。其他本地编号从 `1` 开始。`order` 用 `rank:` 和有符号数保存优先级。原始选项保留摘要列未列出的键。JSON 单元格与文件的空白可以不同。
