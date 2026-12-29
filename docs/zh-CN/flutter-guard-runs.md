[English](../en/flutter-guard-runs.md) | 简体中文 | [한국어](../ko/flutter-guard-runs.md)

# Flutter 对照输入与执行顺序

[检查位置查询](flutter-guards.md) · [列与规则](flutter-guard-fields.md) · [对照用例](flutter-guard-runs.md) · [重新抛出](flutter-rethrows.md) · [构造检查](flutter-predicates.md)

[dui `1620d9deb`](https://github.com/de-novo/dui/tree/1620d9deb64b0aa56e2f20b23b3c8529b5359647) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`sites.tsv`](../evidence/flutter/3.50.4/guards/sites.tsv) · [`nested.tsv`](../evidence/flutter/3.50.4/guards/nested.tsv) · [`expressions.tsv`](../evidence/flutter/3.50.4/guards/expressions.tsv) · [`atoms.tsv`](../evidence/flutter/3.50.4/guards/atoms.tsv) · [`numbers.tsv`](../evidence/flutter/3.50.4/guards/numbers.tsv)

在[组件场景](flutter-widget-runs.md)中固定所属方、分支及先前条件。分别核实首个到达操作、接受值及渲染后果。以下是带源码预测的核查建议。单次比较成功无法验证组件。

## 单项数值比较

`numbers.tsv` 选出单侧已知数值常量的 `1283` 处基本比较，变量为 `int` 的 `529` 处和 `double` 的 `754` 处。按 `atom` 关联 `atoms.tsv`。`side` 为变化的操作数一侧。`relation` 将该值放左边，原来在右边的 `17` 处反转比较方向。`limit` 存常量。采用[原生数字表示](https://dart.dev/resources/language/number-representation)。

- 对应读取 `samples` 和 `results`。`T` 与 `F` 为局部真假。`x` 表示没有相邻值。整数取前一个、相等和后一个。`ca53632` 的界限为无穷，改用有符号 `64` 位整数的最小值、零和最大值。
- [双精度](https://api.dart.dev/dart-core/double-class.html)取可表示的前值、边界和后值。再查负无穷、正无穷、负零与 `NaN`。即使等值比较忽略零的符号也保留它。
- 另用 Dart 算术复核 `6848` 个结果，真 `3332` 个、假 `3516` 个。借整数距离或浮点表示核查 `2547` 对相邻值。无穷外侧的 `17` 个邻位无值。这些是合成数值。负长度、不可能的读取结果或先前被拒的值未必能到达操作。

## 放回操作中核对

| 证据 | 对照与变化 | 核查项 |
| --- | --- | --- |
| [`gx6102`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1706) · [`FC593`](flutter-predicate-bounds.md#fc593) | 将 `sdk45796.2` 从 `0` 改到 `1`。`ca53631` 从假变真。`ca53632` 比较有限整数和正无穷。 | `cp53600` 要求两者通过。首次失败短路。合法正权重仍需要匹配的分组父级。 |
| [`gx3346`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L865) · `gx3347` | 绘制长度 `20` 时将布局长度从 `20` 改至 `21`。恢复顺序，再比较计算后的绘制差额 `1e-10` 和 `1.0000000000000002e-10`。 | `ca35395` 检测布局过大。`ca35397` 检查差值是否严格超过容差。核实舍入后的实际相减结果。两条路径可到同一局部辅助函数的抛出点。 |
| [`gx2496`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L552) · `gx2497` | 比较单维 `NaN`、两个负下限及小于下限的上限。先单独引入再组合。 | 记录首次失败分支、诊断字段与实际施加约束的策略。局部辅助抛出位置本身不能指出违规维度。 |
| [`gx1990`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L622) · [`sdk00059`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L76) | 标签尺寸 `40×20`，合并内边距为 `40×20`、`41×10` 及 `30×21`。 | `ca23539` 比较 `Size` 的两维。`cp23524` 对结果取反。后两种即使面积较小，也在不同维度失败。 |
| [`gx0607`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/picker.dart#L346) · `ca04321` | 核对固定版的两个常量来源。两者均为 `0.003`。 | 此一致性检查没有可变组件输入。排除于变量阈值计数，SDK 变更后复核。 |
| [`gx0396` 至 `gx0400`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L721) | 省略周期并改变是否有默认时长。分别颠倒区间、超出界限或将次数设为 `0`、`1` 与 `null`。 | 先查断言前的回退，再查顺序及范围。`cp01934` 允许空值或正数次数。单独查后续强制读取周期。 |
| [`gx4510`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L363) | 使用 `4` 个 UTF-16 单元的模拟字符串。结束位置设为 `4` 和 `5`，反转选区并改变组合范围。 | 超过长度可能在断言外抛出。通过后核查组合状态是否保留。此比较本身无法确定字素边界。 |
| [`gx4651` 至 `gx4655`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1163) | 对照已挂载同步修改、已释放状态、刚创建未挂载状态及返回异步结果的回调。 | [回调](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1203)在首次断言后、结果检查前执行。区分已发生的修改与之后的重建请求。 |
| [`gx5800`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L171) · `gx5801` | 连接 `0`、`1` 和 `2` 个滚动位置。分别测试读取器与[滚动条诊断](flutter-rethrows.md#gx5957)。 | 第一条断言检查存在，下一条检查唯一。即使跳过断言，之后的唯一项读取也可能独立失败。 |
