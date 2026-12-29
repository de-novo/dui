[English](../en/flutter-registry-storage.md) | 简体中文 | [한국어](../ko/flutter-registry-storage.md)

# Flutter 构造字段与延后依赖

[登记输入](flutter-registry.md) · [数据表说明](flutter-registry-fields.md) · [读写](flutter-registry-access.md) · [类型变化](flutter-registry-values.md) · [模型写入](flutter-registry-writes.md) · [对照步骤](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`constructors-01`](../evidence/flutter/3.50.4/registry/constructors-01.tsv) · [`constructors-02`](../evidence/flutter/3.50.4/registry/constructors-02.tsv) · [`storage-01`](../evidence/flutter/3.50.4/registry/storage-01.tsv) · [`storage-02`](../evidence/flutter/3.50.4/registry/storage-02.tsv)

构造函数可以转交参数、创建其他对象或捕获回调执行时才读取的值。在 [`TextFormField.cursorWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L216) 的 `sdk26851.44` 可看到三种关系。`double` 值可能到达 `TextField.cursorWidth`，也参与构造子项并被 `FormField.builder` 捕获。子项与构建器自身都不是 `double`。

## 还原路径

[`steps-01`](../evidence/flutter/3.50.4/registry/steps-01.tsv) · [`steps-02`](../evidence/flutter/3.50.4/registry/steps-02.tsv) · [`steps-03`](../evidence/flutter/3.50.4/registry/steps-03.tsv) · [`expressions`](../evidence/flutter/3.50.4/registry/expressions.tsv)

1. 从[构造输入](flutter-input-paths.md)开始。将 `sdk` 和参数序号一起使用。内部构造函数或字段可用[文件与位置](flutter-record-fields.md)作键。保留移动选择标记。`18,428` 步中有 `32` 步位于排除单元。
2. 跨文件追踪 `rx`。绑定包括字段初始化参数、父类参数和重定向。后续还可通向初始化表达式或其他构造参数。在表达式内按元素标识统计全部引用。即使目标重复也保留不同位置。
3. 把外层表达式与代入后的预期类型对照。已索引的 `3,869` 个引用均通过分析器严格可赋值查询。另查内部引用类型、操作、分支和闭包。
4. 依下表顺序先最小化路径中最弱的一步，再按长度及有序 `rx` 列表选择。绑定与直接引用代价相同。任何等级均需检查接收处是否位于闭包内。

| 等级 | 步数 | 原有终点对 | 新增 | 含义 |
| --- | --- | --- | --- | --- |
| `bind` · `plain` | 14,712 + 1,521 | 12,086 | 0 | 绑定或简单标识符。即便保持同一值，也需检查时机。 |
| `checked` | 7 | 12 | 0 | 转换或非空检查可能失败。 |
| `selected` | 332 | 383 | 0 | 追踪选中操作数、回退值或分支。 |
| `computed` | 106 | 120 | 0 | 先前[传递图](flutter-handoffs.md)发现了计算。 |
| `nested` | 1,528 | 1,160 | 312 | 表达式中输入位于其他操作之内，例如测试、读取、构造或调用。 |
| `callback` | 222 | 6 | 216 | 此步的所有捕获引用均位于传入表达式内的函数表达式下。 |

## 两种计数为何不同

原依赖检索止于直接传入的函数字面量及源码长度达到 `2,000` 单位的参数，得到 `13,767` 个不同参数与字段对。更窄的[传递](flutter-handoff-fields.md)规则在构造函数内重新关联了 `12,601` 对。其余 `1,166` 对在外层表达式内找到引用。条件中的引用可以改变选择而不提供结果值。

本次保留这些参数。`14` 个构造函数的 `369` 个输入到 `11` 个字段新增 `528` 对，其中 `182` 对由 `FormField.builder` 捕获，`154` 对依赖[`_SemanticsBase.properties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4178)。整体首次出现的字段只有 `sdk46119.2` 到达的 `SystemContextMenu.onSystemHide`。没有新增登记字段或匹配的取值器读取。保留原 ID 和两列路径。

`14,295` 对中有 `1` 条旧路径因重新排序改变。[`StrutStyle.fromTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L350) 的 `sdk29354.12` 同时核对 `rx08618` 与 `rx08619`。包值可经字符串插值及后续初始化影响所选字体。保留实际选中的字符串与包。

## 追踪边界

`expressions` 中 `687` 处引用位于函数内。`closures` 由内向外读取。`marker` 概述一个操作，`operations` 与 `contexts` 保留顺序。各上下文依次读取操作、解析名、细节与类型。`resolved` 仅列出有索引的目标。回查 `read` 所在引用。单列行列号以起点文件为准。

来自 `59` 个参数的 `65` 处引用在 [`outside`](../evidence/flutter/3.50.4/registry/outside.tsv) 停止。其中 `11` 处涉及含 [wrap](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/wrap.dart#L23) 在内的两个库中 [`_AxisSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L20) 的表示构造函数。其余 `54` 处位于 Dart 或固定依赖内。用[外部单元](flutter-access-bases.md)和 [`more-sources`](../evidence/flutter/3.50.4/registry/more-sources.tsv) 定位目标。均通过相同赋值查询。未推断目标内部的存储。
