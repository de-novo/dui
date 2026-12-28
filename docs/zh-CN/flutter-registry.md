[English](../en/flutter-registry.md) | 简体中文 | [한국어](../ko/flutter-registry.md)

# Flutter SDK 与 DUI 登记表双向核对

[追踪界面的主题与样式输入](flutter-bundles.md) · [场景](flutter-bundle-cases.md)

[追踪构造匹配后剩余的值](flutter-origins.md)

[数据表说明](flutter-registry-fields.md) · [读写](flutter-registry-access.md) · [字段路径](flutter-registry-storage.md) · [类型变化](flutter-registry-values.md) · [模型写入](flutter-registry-writes.md) · [对照步骤](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**模型会收到哪个值？** 同一名称可以指构造参数、字段、计算结果或设值器。从调用处的接收者开始，分别核对存储和读回，再追踪定义规则及其条件。后续运行结果按[证据记录](flutter-evidence.md)登记。

## 追踪光标宽度

| 步骤 | 查找位置 | 判断 |
| --- | --- | --- |
| `1` | [`constructors-01`](../evidence/flutter/3.50.4/registry/constructors-01.tsv) · [`comparisons`](../evidence/flutter/3.50.4/registry/comparisons.tsv) | 查找 `TextField.new` 参数 `sdk26699.38` 和 `TextFormField.new` 参数 `sdk26851.44`。两者都声明 `double` 和 `dv121`。对照省略、`6` 和 `10` 逻辑像素。 |
| `2` | `fs04310` · `fs04330` · [`expressions`](../evidence/flutter/3.50.4/registry/expressions.tsv) | `rx07523` 存储首个值。[表单构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L279)中的 `rx07673` 将第二个值传给首个构造函数。保留 `u340:216C19` 的闭包。两条路径都到达 `sdk26809`。 |
| `3` | [`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) · [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv) | `fr2267` 选中 [`TextField.cursorWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L646)。原始声明分类为 `unclassified`，明确登记是另一份证据。 |
| `4` | [`definitions`](../evidence/flutter/3.50.4/registry/definitions.tsv) · [`writes`](../evidence/flutter/3.50.4/registry/writes.tsv) · [`destinations`](../evidence/flutter/3.50.4/registry/destinations.tsv) | `entries/712` 的 `rw181` 只有 `ra182` 一次写入。沿 [`dp`](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/foundation/kinds.rs#L283) 追踪到 `caretWidth`，核对目标字段、单位、部位、状态、最终取值和来源。 |
| `5` | [GPUI](flutter-model.md) · [Host](flutter-host-evidence.md) | 两端按相同值和状态关联。属性的既有记录无法识别是哪个构造函数提供了该值。[CLI 边界](flutter-migration.md)仍然适用。 |

## 核对计数

[固定登记表](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native-inputs/flutter.v1.json)和[定义项](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native.v1.json)给出 `3,740` 个接收者键。全部在移动范围的 `797` 个导出类型上解析。按选中成员对每个键计一次。原读取器的分类属于声明，多个键可以共享声明。

| 路径 | `style` | `unclassified` | `privateOwner` | `container` | 合计 |
| --- | --- | --- | --- | --- | --- |
| `linked` | 1,375 | 1,173 | 20 | 0 | 2,568 |
| `bundle` | 47 | 171 | 0 | 0 | 218 |
| `noWrites` | 30 | 17 | 2 | 0 | 49 |
| `unconverted` | 92 | 779 | 33 | 1 | 905 |
| 合计 | 1,544 | 2,140 | 55 | 1 | 3,740 |

反向查 [`style`](../evidence/flutter/3.50.4/registry/style.tsv) 。`1,672` 条[样式候选](flutter-style-gaps.md)中，`1,542` 条是选中字段，`101` 条是与已登记读取键同名的独立设值器。逐一检查[缺失的 `23` 个公开路径](flutter-missing-paths.md)。`6` 个未导出的替代声明另计。仅按名称匹配会漏掉写入端，还会多计两次继承选择。

## 本次核对范围

回读 `21` 张[表](flutter-registry-fields.md)的 `79,803` 行。用[相同覆盖设置](flutter-implementations.md)重复官方分析器查询，与原有 `2,617` 份值签名和接收者接口一致。两次构造扫描的 `714` 个源单元和诊断一致。按规则还原的 `8,474` 个不同接收者与属性对和[矩阵](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/support-matrix.v1.json)双向相符。

以上是静态关联。各提议案例的分支可达性、调用、运行时选型、实际样式、输出和独立对照仍为 `unverified`。本次未运行应用、构建、宿主或渲染器。保留 [#1495](https://github.com/de-novo/dui/issues/1495)、[#2038](https://github.com/de-novo/dui/issues/2038)、[#2048](https://github.com/de-novo/dui/issues/2048) 作为独立关口。
