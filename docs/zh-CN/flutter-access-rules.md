[English](../en/flutter-access-rules.md) | 简体中文 | [한국어](../ko/flutter-access-rules.md)

# Flutter 访问路径判定规则

[查找](flutter-access-paths.md) · [连接规则](flutter-access-rules.md) · [继承定义](flutter-access-bases.md) · [案例](flutter-access-cases.md) · [API 索引](flutter-index.md)

[dui `6b830816f`](https://github.com/de-novo/dui/tree/6b830816f712b2d1431c2505f60347ad2fcce82a) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

采用[固定声明源](flutter-record-fields.md)及[独立索引版本](flutter-index.md)。在 [Dart 包装对照](flutter-operation-fields.md)下重复导出和成员调查，原字段及顺序一致。新增标记描述分析器所见的声明。使用前检查导入方适用限制。

## 连接一个导出项

| 字段 | 规则 |
| --- | --- |
| `exposure` · `kind` · `id` | 按 [Dart 导入规则](https://dart.dev/language/libraries)解析准确库名和写法，包括前缀、显示与隐藏。导出项连接一个元素标记。键与所测版本一起保留。 |
| `type` · `source` | 解析类型、函数签名、别名目标或扩展接收者及定义来源。定义库可不同于导入库。 |
| `flags` · `classFlags` | 分析器报告的声明标记、类修饰或能力。抽象所有者可能提供工厂。判定调用前核查相应构造。 |
| `indexName` · `indexLink` | `target` 将 6,385 个导出项连到索引声明，`fieldWrite` 经共享变量连接 112 个设值器，`none` 覆盖 73 个依赖导出，`separateWrite` 保留 2 个未独立匹配顶层项的显式设值器。 |

单独核查 `foundation.debugDefaultTargetPlatformOverride=` 和 `scheduler.timeDilation=`。只按名称还会合并四对 SDK 所有者。即使短签名显示相同类型名也要用下列 ID。

| 名称 | `dart:ui` | 框架 |
| --- | --- | --- |
| `Gradient` | `sdk00655` · [`dart:ui.Gradient`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5031) | `sdk28746` · [`painting.Gradient`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L147) |
| `Image` | `sdk00496` · [`dart:ui.Image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1950) | `sdk41024` · [`widgets.Image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L249) |
| `StrutStyle` | `sdk01665` · [`dart:ui.StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2272) | `sdk29341` · [`painting.StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L13) |
| `TextStyle` | `sdk01621` · [`dart:ui.TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1735) | `sdk29521` · [`painting.TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L36) |

## 解析访问路径

| 字段 | 规则 |
| --- | --- |
| `owner` · `receiver` · `scope` · `access` | 合起来唯一。`ctor` 与 `static` 属于指定类。`local` 与 `inherited` 区分实例成员。`extension` 要解析扩展。`new` 选构造。分开 `call`、`read` 及 `write`。写入名称末尾等号标识设值器。 |
| `target` · `origin` · `declaration` | 目标 ID、声明类型 ID 与分析器名称。字段能提供读写两侧，私有基类可声明公开成员。生成形式中 `target` 指所有者，须结合 `source`。 |
| `resolvedType` | 代入接收者类型后的成员签名。在调用处重新检查可空性及可选参数。区分泛型返回与具体接收者的读取。 |
| `indexName` | 所选文档键。属性页可同时覆盖读写。保留 `unary-`、`-` 和 `[]=` 等运算符。构造键保留重复的所有者名称。 |

## 计入缺项前先解析目标

| `source` | SDK | 有索引 | 无索引 | 其他所有者 |
| --- | --- | --- | --- | --- |
| `reader` | 62772 | 32840 | 29932 | 0 |
| `internal` | 446 | 390 | 56 | 0 |
| `implicit` | 434 | 168 | 266 | 2 |
| `values` | 221 | 221 | 0 | 0 |
| `formal` | 1 | 1 | 0 | 0 |
| `primary` | 1 | 1 | 0 | 0 |
| `dart` | 8439 | 261 | 8178 | 533 |
| `listen` | 317 | 6 | 311 | 30 |
| `characters` | 0 | 0 | 0 | 85 |
| `vector_math` | 0 | 0 | 0 | 137 |
| `meta` | 0 | 0 | 0 | 1 |
| Σ | 72631 | 33888 | 38743 | 788 |

`reader` 指[原始记录](flutter-records.md)，`internal` 指[内部目标](../evidence/flutter/3.50.4/internal-targets.tsv)。`implicit` 为默认构造，`values` 为生成枚举列表。`primary` 和 `formal` 指[扩展类型构造与表示字段](flutter-index.md)。其余来源查[外部目标表](../evidence/flutter/3.50.4/external-targets.tsv)。

选取的 35,967 个索引项分为 14 个库键、2,943 个不同顶层目标和 33,010 个不同成员键。最后一组有 878 个键同时绑定两侧，共 33,888 个访问侧。选中项均已匹配。对照仅涵盖记录版本的这些库。

## 适用性核查

成员标记重叠并在继承路径重复。`protected` 或 `testing` 的并集为 5,376 条路径。不能仅据名称确定外部客户端能否调用。横线不免除其他限制。

| `flags` | 路径 | 核查 |
| --- | --- | --- |
| `external` | 8200 | 底层实现与目标平台 |
| `protected` | 5246 | 子类和调用语境 |
| `abstract` | 1522 | 运行时选中的具体实现 |
| `deprecated` | 406 | 使用前检查版本和替代路径 |
| `testing` | 404 | [测试可见性](https://pub.dev/documentation/meta/1.19.0/meta/visibleForTesting-constant.html)与源码位置 |
| `factory` | 178 | 重定向及实际构造类 |
| `overriding` | 125 | 重写目的与调用语境 |
| `internal` | 4 | 包范围和功能条件 |

选定 SDK 索引外只有 2 个本地实例路径，即 `WidgetsBinding.windowingOwner` 的[读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1785)与[写入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1811)。两者均为内部使用并检查窗口功能开关。关闭时会出现错误。排除在普通移动输入计数之外。
