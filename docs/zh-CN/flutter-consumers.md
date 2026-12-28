[English](../en/flutter-consumers.md) | 简体中文 | [한국어](../ko/flutter-consumers.md)

# Flutter 声明的使用方

[声明角色](flutter-roles.md) · [参数流](flutter-field-uses.md) · [分派](flutter-dispatch.md) · [官方示例和测试](flutter-sample-uses.md) · [待查问题](flutter-use-gaps.md) · [场景](flutter-use-scenarios.md)

[dui eb08fe8ef](https://github.com/de-novo/dui/tree/eb08fe8ef0aa5f0e572075dff79a73ed46b2039c) · [Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) · `Dart 3.14.4` · [`analyzer 14.8.0`](https://pub.dev/packages/analyzer/versions/14.8.0) · [#2033](https://github.com/de-novo/dui/issues/2033)

调用方可能传值，构造器可能存储它，另一个成员可能读取它。需分别检查。原 47,664 个标识中，18,153 个在下述规则下具有框架体内的直接取值或操作引用。主体、声明和断言均未匹配引用的 21,168 个中，[外部对照](flutter-sample-uses.md)在示例或测试里找到 4,841 个。以上计数不能确认路径已执行或产生显示效果。

## 对齐源码范围

采用[相同的解析单元](flutter-declarations.md)，保留随附的 `dart:ui` 映射及 237 个错误。按源文件与首片段偏移建立基础元素索引。变量合成的访问器使用变量键。独立检查声明种类与参数所有者。57,264 个声明键与 38,200 个形参键均互异。按文件、行列连接原位置，含[范围核对的 80 项](flutter-areas.md)。一个名称可能同时对应参数、字段和取值器。

| 引用目标 | 数量 | 处理 |
| --- | --- | --- |
| 原采集器 | 437,382 | 核对种类与所有者后分配到 47,664 个标识之一。 |
| 其他已索引声明与形参 | 153,792 | 单独保留私有字段、方法输入等中间目标。 |
| 此索引无键 | 5,624 | 4,205 处参数引用、1,402 处导入前缀与 17 处构造引用。保留未匹配位置，包括私有 [`_AxisSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L20) 主构造器。 |
| 隐式构造器 | 646 | 479 处创建、162 处隐式基类调用和 5 处显式基类调用指向类键。区分[隐式构造](flutter-construction.md)。 |
| 种类冲突 | 136 | 枚举键上有 66 处字段读取。扩展类型键有 47 处字段读取和 23 处构造。见 [`BaselineOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985)。保留访问角色并与类型统计分开。 |
| Σ | 597,580 | 单个表达式可提供构造、类型及多处参数引用。 |

## 按优先级归类

遍历 695 个框架与 19 个引擎 Dart 单元。保留最近的声明类型、顶层声明或成员、源码位置、解析出的基础目标、操作和上下文。嵌套函数计入外层声明。排除注释、注解、局部符号及两根目录外的目标。嵌套操作可能被短路、延迟或永不执行。

先确定引用上下文。外层断言优先于主体和声明。主体含函数体、字段值、枚举常量、构造初始化及解析的工厂或基类构造连接。其余取声明上下文。主体内先分出类型目标，再分出传参和字段初始化，最后为其他操作。各标识最终按下列顺序取首个出现的组。

| ID | 引用 | 声明 | 依据 |
| --- | --- | --- | --- |
| B | 166,811 | 18,153 | 主体取值、调用、运算、写入或构造。 |
| S | 118,744 | 4,980 | 主体中按名或位置绑定的参数，或显式构造字段初始化。 |
| T | 88,259 | 2,018 | 主体类型、别名或类型所有者引用。 |
| G | 11,537 | 657 | 断言，含内部函数。 |
| D | 52,031 | 688 | 含签名和默认参数的其他声明上下文。 |
| N | 0 | 21,168 | 无匹配入向引用。核查字段传递、继承分派和外部使用。 |

21,142 个标识只有一组引用，4,703 个有两组，650 个有三组，一个有四组。最后一项需将 [`Color` 参数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L132)与取值器分开。重复生成数据能显著增加次数。[`Offset` 的两个参数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L118)各有 29,524 个位置引用。

## 原判定

| 分组 | 声明 | B | S | T | G | D | N | 引用 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `alias` | 8109 | 98 | 3880 | 52 | 421 | 275 | 3383 | 46094 |
| `container` | 4491 | 1611 | 0 | 1966 | 18 | 376 | 520 | 196537 |
| `style` | 1672 | 1654 | 0 | 0 | 0 | 0 | 18 | 10421 |
| `unclassified` | 20698 | 12526 | 1100 | 0 | 196 | 9 | 6867 | 164207 |
| `value` | 12694 | 2264 | 0 | 0 | 22 | 28 | 10380 | 20123 |
| Σ | 47664 | 18153 | 4980 | 2018 | 657 | 688 | 21168 | 437382 |

| 原因 | 声明 | B | S | T | G | D | N | 引用 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `constructor-field-initializer` | 7763 | 98 | 3880 | 0 | 421 | 0 | 3364 | 43442 |
| `constructor-parameters` | 2132 | 1611 | 0 | 0 | 4 | 7 | 510 | 58161 |
| `dart-member-effect-not-reviewed` | 5684 | 5505 | 4 | 0 | 10 | 0 | 165 | 29614 |
| `dart-type-alias` | 346 | 0 | 0 | 52 | 0 | 275 | 19 | 2652 |
| `declared-presentation-type` | 1464 | 1446 | 0 | 0 | 0 | 0 | 18 | 9149 |
| `declared-state-presentation-type` | 107 | 107 | 0 | 0 | 0 | 0 | 0 | 722 |
| `declaring-type` | 2359 | 0 | 0 | 1966 | 14 | 369 | 10 | 138376 |
| `enum-constant` | 910 | 798 | 0 | 0 | 15 | 10 | 87 | 8657 |
| `library-constant` | 120 | 91 | 0 | 0 | 0 | 3 | 26 | 753 |
| `numeric-style-measure` | 101 | 101 | 0 | 0 | 0 | 0 | 0 | 550 |
| `resolve-constructor-and-inherited-arguments` | 4635 | 1938 | 1096 | 0 | 18 | 0 | 1583 | 81003 |
| `screen-effect-not-reviewed` | 10379 | 5083 | 0 | 0 | 168 | 9 | 5119 | 53590 |
| `static-dart-constant` | 11664 | 1375 | 0 | 0 | 7 | 15 | 10267 | 10713 |

## 源码形式

| 分组 | 声明 | B | S | T | G | D | N | 引用 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `dart-alias` | 346 | 0 | 0 | 52 | 0 | 275 | 19 | 2652 |
| `dart-class` | 2359 | 0 | 0 | 1966 | 14 | 369 | 10 | 138376 |
| `dart-constructor` | 2132 | 1611 | 0 | 0 | 4 | 7 | 510 | 58161 |
| `dart-enum-value` | 910 | 798 | 0 | 0 | 15 | 10 | 87 | 8657 |
| `dart-field` | 18496 | 8060 | 4 | 0 | 22 | 15 | 10395 | 48982 |
| `dart-function` | 133 | 67 | 0 | 0 | 21 | 1 | 44 | 1424 |
| `dart-getter` | 2988 | 1782 | 0 | 0 | 41 | 0 | 1165 | 25499 |
| `dart-library-getter` | 21 | 15 | 0 | 0 | 0 | 0 | 6 | 214 |
| `dart-library-setter` | 2 | 1 | 0 | 0 | 1 | 0 | 0 | 3 |
| `dart-method` | 7101 | 3142 | 0 | 0 | 60 | 8 | 3891 | 25980 |
| `dart-parameter` | 12398 | 2036 | 4976 | 0 | 439 | 0 | 4947 | 124445 |
| `dart-setter` | 571 | 508 | 0 | 0 | 0 | 0 | 63 | 1887 |
| `dart-variable` | 207 | 133 | 0 | 0 | 40 | 3 | 31 | 1102 |

## 操作核对

按解析的 AST 读取 [Dart 运算](https://dart.dev/language/operators)和[构造路径](https://dart.dev/language/constructors)。从[复合赋值](https://pub.dev/documentation/analyzer/latest/dart_ast_ast/CompoundAssignmentExpression-class.html)读取写目标及旧值读取。包含模式字段、模式赋值、索引与其他运算符目标。仅统计目标在选取范围内解析的运算。起点相同的嵌套表达式按运算符词元区分。

标识符排除声明点、赋值目标和重复构造选择器。区分按名调用、函数接收者与显式 `call` 接收者。逐个实参跟踪解析出的形参与所有者。构造可产生实例、引用、重定向及隐式或显式父类调用。[字段形参](https://pub.dev/documentation/analyzer/latest/dart_element_element/FieldFormalParameterElement-class.html)及父类形参另记入[传递分析](flutter-field-uses.md)。在线 API 说明检查方式，数字采用固定分析器。

| 操作 | 主体 | 断言 | 声明 | 引用 |
| --- | --- | --- | --- | --- |
| `callReceiver` | 270 | 2 | 0 | 272 |
| `construct` | 54939 | 962 | 145 | 56046 |
| `factoryTarget` | 32 | 0 | 0 | 32 |
| `functionReceiver` | 356 | 39 | 0 | 395 |
| `implicitSuper` | 1673 | 0 | 0 | 1673 |
| `initialize` | 663 | 0 | 0 | 663 |
| `invoke` | 21809 | 857 | 0 | 22666 |
| `label` | 36604 | 123 | 39 | 36766 |
| `operator` | 3612 | 602 | 0 | 4214 |
| `patternRead` | 52 | 2 | 0 | 54 |
| `position` | 81477 | 1001 | 115 | 82593 |
| `read` | 99526 | 6264 | 4379 | 110169 |
| `redirect` | 24 | 0 | 0 | 24 |
| `super` | 383 | 0 | 0 | 383 |
| `tearOff` | 3 | 0 | 0 | 3 |
| `type` | 69564 | 1593 | 47353 | 118510 |
| `updateRead` | 115 | 1 | 0 | 116 |
| `write` | 2712 | 91 | 0 | 2803 |

成员设置器有 1,831 处主体写入和 56 处断言写入。库设置器相应有 1 处和 2 处。区分构造器初始化字段与经设置器写入。对照 [`RichText` 更新](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6685)与 [`RenderParagraph` 设置器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L423)。写入可能提前返回。后续须观测实际失效、重排和绘制。

## 复核单行

按[清单规则](platform-inventory.md)在本地保留 SDK 和明细行。按采集顺序用制表符连接以下项目。采用十进制计数与 UTF-8，每行末尾 LF，不写表头。此简短签名可发现分组变化，无法证明调用图等价。

1. `identity`、首组、`B S T G D` 顺序的各组次数。
2. 每项声明的[分派](flutter-dispatch.md)标记，形参用 `-`。每个形参的[传递](flutter-field-uses.md)标记，声明用 `-`。
3. [外部源码使用](flutter-sample-uses.md)依次为示例和测试，每项取 `1` 或 `0`。

SHA-256 · `b2bbdea67cab1f65c3c471102cb8d63d5d4576c3ab8cc7552fe6129d075f40fe`
