[English](../en/flutter-sample-values.md) | 简体中文 | [한국어](../ko/flutter-sample-values.md)

# Flutter 样本输入与 SDK 值

[520 个样本](flutter-sample-index.md) · [重放](flutter-sample-controls.md) · [别名类型](flutter-alias-types.md) · [别名查询](flutter-alias-index.md)

[dui `7082ef944`](https://github.com/de-novo/dui/tree/7082ef944dca12718ddb514effdbc495b482eb09) · [Flutter `3.50.4`](flutter-declarations.md)

**重放从 SDK 声明开始。** 存档输入是供转换器使用的事实，可以包含编码对象、观测值或负例。[520 个样式行](flutter-fixture-style.md)中，四行对只有两个值的枚举使用数字，两行在整数位置使用小数，另三行超过明确的数值上限。保留这九个例子。存储输出无法证明 SDK 调用有效。

通过[行索引](flutter-sample-index.md)查看声明和原始值。用[配对对照](flutter-sample-controls.md)检查透明度、绘制顺序、弹性、透视、可见性与状态。复用样本前核对另一接收者的[解析类型](flutter-alias-types.md)。此处仅作静态分析，登记覆盖范围未变。

## 存档值分类

读取[样本版本](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json)的全局 `SM` 序号。替换别名前使用接收者上[选定的 SDK 成员](flutter-declarations.md)。先看 JSON 值，再看解析的值类型。JSON 整数标记可表示 `double` 字段中的整数值。不可据此推断 Dart 变量类型。

| 代码 | 行 | 顶层形式 | 后续核查 |
| --- | --- | --- | --- |
| D | 134 | `double` 或 `double?` 对应 93 个整数及 41 个小数标记 | 范围、有限性、单位、默认值、其他参数及断言模式。 |
| I | 9 | `int` 或 `int?` 的整数标记 | 行数、项数等边界与依赖。 |
| I! | 1 | [SM1001](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26283) · `OpacityLayer.alpha` | 整数位置出现小数。缩放前核对单位。 |
| E! | 4 | `SliverPaintOrder` | 数字 `3` 无法确定 SDK 枚举值。分开核查绘制与命中顺序。 |
| N | 6 | [SM864](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22702) · [SM912](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24235) · [SM988](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L25861) · [SM1134](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29568) · [SM1244](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L32097) · [SM1282](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33303) | 先解析对象、取样状态、当前动画或缩放策略。 |
| B | 54 | `bool` 或 `bool?` 的布尔值 | 区分省略、空值、假和真。 |
| V | 1 | [SM1008](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26401) · `ValueNotifier<bool>` | 记录通知对象及读取时点。 |
| E | 70 | 枚举成员名精确匹配 | 48 个枚举中有 54 个不同类型和值的组合。符号身份本身不能确认效果。 |
| T | 3 | [SM924](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24460) · [SM975](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L25627) · [SM983](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L25767) | 检查字素长度、省略处理或字体可用性。 |
| ∞ | 6 | 可空双精度值的字符串 `infinity` | 解析特定标记后检查父约束。不可把无穷大当成最终盒尺寸。 |
| K | 6 | [SM861](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22647) · [SM902](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L23991) · [SM903](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24014) · [SM996](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26070) · [SM1105](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29012) · [SM1247](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L32145) | 按名称解析对齐、位置、区域设置或选择控件对象。 |
| L | 24 | 数组 | 核查颜色与色彩空间、矩阵顺序、按索引的宽度、装饰、后备字体及阴影顺序。 |
| O | 202 | 对象 | 保留嵌套路径及提供的字段。检查 [SM1121](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29292) 的 `flex` 及 [SM1292](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33521)、[SM1293](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33542) 的复合可见性值。 |

## 连接成员与构造

将库、接收者类及成员写法与该类的[构造参数名](flutter-arguments.md)匹配，包含命名构造。对每个参数，沿已记录的字段初始化或父类参数传递链追踪最终字段，与所选 SDK 成员对照声明标记。索引分子是同一字段的匹配位置数，分母是所有同名参数位置数。即使无此连接，其他初始化、工厂、取值器、校验与继承仍可影响结果。

| 连接 | 输入 | 行 | 核查 |
| --- | --- | --- | --- |
| 所有同名位置 | 304 | 467 | 按构造检查提供值、条件及默认值。 |
| 部分位置 | 4 | 4 | `AlertDialog.scrollable`, `InputDecoration.floatingLabelAlignment`, `Positioned.bottom`, `Positioned.top` |
| 仅名称匹配 | 37 | 42 | 检查取值器、转发正文或私有存储。 |
| 无匹配位置 | 7 | 7 | [SM806](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L21455) – [SM812](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L21541) · `Paint`, `Path` |

四条部分连接的路径需将 `AlertDialog.adaptive`、`InputDecoration.collapsed` 与 `Positioned.directional` 和直接连接的构造分开。513 行有同名位置，其中 511 行在所有匹配位置的参数类型写法和成员值类型写法一致。[SM1008](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26401) 与 [SM1106](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29018) 两个例外都涉及 `showCursor`。两种默认值见[对照步骤](flutter-sample-controls.md)。

## 数值边界及条件

收集引用匹配参数标记的[构造断言](flutter-checks.md)。每行对每个位置只计一次。全部输入中有 89 种写法的 132 行连到 109 个不同位置。仅计数值 `D` 和 `I` 时，143 行中 77 行连到 82 个不同位置，共 108 个行与位置组合。其他 66 行没有匹配到此类断言。另查设值器、被调代码及父约束。

| 代码 | 行与位置对 | 已提供数字时 |
| --- | --- | --- |
| P | 49 | `x > 0` |
| Z | 26 | `x ≥ 0` |
| U | 8 | `perspective ≤ 0.01` |
| M | 1 | `magnificationScale ≠ 0` |
| O | 1 | `0 ≤ opacity ≤ 1` |
| H | 1 | `height` 必须与自身相等，从而排除 `NaN`。 |
| C | 22 | 依赖其他参数。固定这些值后测试冲突组合。 |

67 行有独立数值检查，15 行有组合条件，五行两者都有。86 个独立对照中，算术上不满足的仅为三个透视行的四次上限比较。`ListWheelScrollView` 的两个构造各占一处。此处仅对照源码条件，没有执行断言或发布构建。

| 行 | 固定或分别改变 |
| --- | --- |
| [SM783](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L21060) | `minSize`, `minimumSize` |
| [SM835](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22069) · [SM836](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22093) · [SM837](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22117) | `radius`, `minRadius`, `maxRadius` |
| [SM922](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24432) | `minLines`, `maxLines`, `expands` |
| [SM1140](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29685) | `itemExtent`, `prototypeItem`, `itemExtentBuilder` |
| [SM1183](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30464) – [SM1186](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30533) | `top`, `bottom`, `height` · `left`, `right`, `width` |
| [SM1198](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30817) – [SM1201](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30886) | `minThumbLength`, `minOverscrollLength` |
