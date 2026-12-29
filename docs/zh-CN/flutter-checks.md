[English](../en/flutter-checks.md) | 简体中文 | [한국어](../ko/flutter-checks.md)

# Flutter 构造函数约束

[SDK 全部检查及构造函数外的失败](flutter-guards.md)

[局部对照值、源码路径与异常触发条件](flutter-predicates.md)

在[组件索引](flutter-widget-checks.md)或[引擎与框架索引](flutter-sdk-checks.md)查找构造函数，再使用下列类别及[边界与异常案例](flutter-guard-cases.md)。另行追踪[参数转发](flutter-values.md)及[回调签名](flutter-callables.md)。这是 [#2033](https://github.com/de-novo/dui/issues/2033) 的验证设计结果。行为运行均未验证。

## 范围与独立复核

以 Dart 3.14.4 和 analyzer 14.8.0 复核[声明版本](flutter-declarations.md)的 714 个解析单元。全部 23,623 条形参记录均按源码位置、基础元素与类型显示匹配。遍历所属声明下的断言及抛出表达式，包括闭包。以文件、行和列识别位置。包含所追踪构造函数检查的三个 `dart:ui` 文件与引擎源码逐字节相同。保留固定版本审查中的分析器限制。

| 所属记录声明 | `assert` | `throw` |
| --- | --- | --- |
| `dart-constructor` | 998 | 59 |
| `dart-method` | 2115 | 237 |
| `dart-getter` | 112 | 50 |
| `dart-setter` | 115 | 6 |
| `dart-function` | 77 | 28 |
| `dart-library-getter` | 1 | 3 |
| `dart-library-setter` | 1 | 1 |
| 快照键以外 | 2392 | 234 |
| Σ | 5,811 | 618 |

快照的 2,132 个显式构造函数中，468 个含断言，39 个含抛出表达式，并集为 492 个。其余 1,640 个未记录这两种局部检查。约束仍可能来自父构造调用、字段初始化、设置器、构建器、后续渲染、平台绑定或数据。局部计数无法证明取值域无限制。

998 处断言中，882 处在初始化列表，116 处在语句中。554 处直接引用一个局部参数，371 处引用多个，73 处无直接引用。语句中 5 处嵌套于其他断言，1 处在[延迟分隔构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L317)内。保留嵌套及触发条件。[Dart 断言](https://dart.dev/language/error-handling#assert)可被禁用。分开观测常量求值、启用断言、普通运行时检查和发布行为。

## 每个条件的检查类别

按该版本分析器 AST 条件显示分组，依据待检查风险指定一个主要类别。保留每次出现及完整表达式。614 种形式中有 438 种只出现一次，176 种重复出现。最常见条件出现 28 次，要求可为空的阴影高度非负。语法相同不表示默认值或效果相同。

每行分别统计不同条件、位置、类别内不同构造函数及直接引用至少一个局部参数的位置。构造函数可跨类别。示例链接指向实际检查处。

| 类别 | 形式 | 位置 | 构造函数 | 直接 | 示例 | 验证设计 |
| --- | --- | --- | --- | --- | --- | --- |
| `positive` | 49 | 121 | 72 | 120 | [`CupertinoSlider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L90) | 负数、0 和正数。允许时重复省略和空值。 |
| `nonnegative` | 95 | 198 | 113 | 198 | [`ActionChip.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_chip.dart#L125) | 浮点数含正负零。核查有效的零会隐藏绘制还是保留细线。 |
| `bound` | 64 | 93 | 64 | 93 | [`Stepper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L233) | 分别测试固定边界、非零要求、掩码与特殊哨兵。 |
| `finite` | 11 | 15 | 8 | 13 | [`TextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L514) | 分别比较正负无穷与 NaN。单向检查未必排除两种无穷。 |
| `relation` | 39 | 57 | 41 | 56 | [`RangeSlider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L178) | 输入相同、次序反转，再仅改变一个端点。包括符号及派生限制。 |
| `count` | 28 | 39 | 33 | 37 | [`DataTable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L503) | 空、最小、长度不符、重复、缺键及单项违规。 |
| `index` | 18 | 20 | 19 | 20 | [`DropdownButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1022) | 首项、末项、越界、缺失、唯一匹配与多个相等匹配。 |
| `geometry` | 15 | 28 | 20 | 28 | [`DragUpdateDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/drag_details.dart#L128) | 分量有效性、正交轴、均匀边缘、尺寸和关联增量。 |
| `date` | 26 | 32 | 10 | 26 | [`CupertinoDatePicker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L361) | 时钟来源、含端点的日期、间隔整除、启用模式、选择谓词和时长单位。 |
| `text` | 25 | 30 | 20 | 23 | [`RenderEditable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L348) | 测试空内容、代码单元、字素、特殊占位符、语言标签和编辑后范围。 |
| `choice` | 71 | 106 | 79 | 106 | [`ReorderableListView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/reorderable_list.dart#L128) | 测试备选项组合，均无或均有不合法时作为负对照。 |
| `needs` | 59 | 89 | 66 | 88 | [`RawAutocomplete.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L192) | 逐项移除前置值或配对值，单独核查反向依赖。 |
| `mode` | 55 | 98 | 73 | 93 | [`Visibility.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L257) | 单独和组合切换相关标记或枚举值。包含不可达或明确拒绝的分支。 |
| `helper` | 13 | 17 | 15 | 15 | [`SliverList.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L317) | 追踪验证器或构建器内部的分支、输入及求值时刻。 |
| `lifetime` | 10 | 12 | 9 | 5 | [`DisposableBuildContext.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/disposable_build_context.dart#L33) | 核查挂载、销毁、归属、注册及平台相关状态。 |
| `debug` | 36 | 43 | 33 | 4 | [`InkSparkle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L165) | 将诊断、分配追踪、内部记录及仅测试时初始化与公开允许值分离。 |
| Σ | 614 | 998 | — | 925 | — | — |

保留逻辑分组。仅递归拆分外层逻辑与及逻辑或得到 1,726 个项。可能发生短路求值或重复。对每个相关项，先将前置条件固定在可达状态，尽量只改变该项，再检验完整表达式。不可达组合如实记录。
