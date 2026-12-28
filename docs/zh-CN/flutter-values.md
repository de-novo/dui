[English](../en/flutter-values.md) | 简体中文 | [한국어](../ko/flutter-values.md)

# Flutter 值、转发及校验

[按名称查找组件](flutter-widget-lookup.md) · [追踪输入](flutter-widget-counts.md) · [查询案例](flutter-widget-comparisons.md)

[按声明查找参数](flutter-arguments.md) · [枚举取值域](flutter-enums.md) · [遗漏的构造函数](flutter-construction.md)

在 [5258b2fc4](https://github.com/de-novo/dui/tree/5258b2fc41663a053874630ab7315eadf954910b) 对 Flutter 3.50.4 重复[声明复核](flutter-declarations.md)。逐个参数分记能否省略、能否传 null、目标存储什么，以及组件在什么条件下使用该值。

## 构造函数调查范围

2,132 条显式记录包含 1,990 个生成式构造函数和 142 个工厂。其中 51 个生成式构造函数调用同类的其他构造函数，72 个工厂重定向。唯一的外部工厂属于范围外的网页记录。计数限定于此快照。

分析器构造函数列表与源码收集器相比，导出所有者另有 434 个公开隐式条目，包括 98 个具体类、118 个抽象类和 218 个枚举。普通无参构造候选仅来自具体类，提出用例前检查可构造性。[`BaselineOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart) 扩展类型的公开主构造函数也在显式记录之外。它要求位置参数 `double?`。null 表示没有基线，区别于 0。

## 省略值需追踪到目标

[Dart 重定向工厂](https://dart.dev/tools/diagnostics/default_value_in_redirecting_factory_constructor)不能指定默认值。解析 `redirectedConstructor`，具名参数按名称、位置参数按序号匹配，再追踪父级参数。工厂可能声明更窄的输入类型。保留双方签名、类型替换及选择的条件导入。

| 省略路径 | 全部调用 | 构造函数 | 无接收路径 |
| --- | --- | --- | --- |
| 必需 | 10,130 | 2,479 | 1,981 |
| 本地表达式 | 3,130 | 2,647 | 1,609 |
| 父级表达式 | 499 | 499 | 490 |
| 父级无表达式 | 1,560 | 1,560 | 1,530 |
| 工厂目标表达式 | 47 | 47 | 43 |
| 工厂目标无表达式 | 95 | 95 | 59 |
| 无表达式的抽象或外部方法 | 127 | 0 | 0 |
| 其他无表达式的可选参数 | 8,035 | 5,641 | 2,704 |
| Σ | 23,623 | 12,968 | 8,416 |

206 个重定向工厂参数中有 64 个必需、142 个可选。可选参数中 47 个到达默认表达式，95 个到达无表达式的可空目标。需核对实现的 127 个方法参数中有 120 个抽象、7 个外部。调用时检查具体实现。方法本地默认表达式也可能被重写。

- [`EdgeInsetsGeometry.only`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/edge_insets.dart) · 各边按名称传给 `EdgeInsets.only`。依次省略一边并与显式 0.0 对照。不允许显式 null。
- [`AlertDialog.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart) · 调用方可选参数 `insetPadding` 不允许传 null，省略时目标可接收 null。比较几何形状前检查平台分支、主题和视图边距。
- [`SearchAnchor.bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart) · `searchController` 和 `textCapitalization` 在目标处也放宽了类型。分别追踪控制器所有权与搜索栏主题。[`Key`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart) 将 `String` 传给泛型目标。保留类型参数。

## 取值范围

别名解析后使用分析器的外层类型。先区分函数和枚举。简单类型使用完整显示名称，`List / Set / Map / Iterable` 和 `WidgetStateProperty` 使用外层名称。问号列仅统计外层可空后缀。末列统计本地断言直接引用的参数数。

| 外层类型 | 参数 | 必需 | `?` | 断言 |
| --- | --- | --- | --- | --- |
| `bool` | 1,493 | 81 | 324 | 91 |
| `double` | 1,430 | 327 | 612 | 417 |
| `int` | 430 | 130 | 137 | 118 |
| 枚举 | 1,192 | 116 | 498 | 62 |
| `Color` | 1,159 | 77 | 1,019 | 59 |
| 函数 | 1,149 | 218 | 956 | 68 |
| `Key` | 733 | 1 | 732 | 3 |
| `Widget` | 670 | 293 | 389 | 38 |
| `String` | 605 | 162 | 421 | 52 |
| 集合 | 372 | 144 | 167 | 59 |
| `WidgetStateProperty` | 205 | 1 | 204 | 3 |
| `Duration` | 123 | 28 | 40 | 8 |
| 其他 | 3,407 | 901 | 2,131 | 274 |
| Σ | 12,968 | 2,479 | 7,630 | 1,252 |

- 218 个必需参数允许 null。另有 7 个不带问号的可选 `dynamic` 参数。泛型需先核对应用中的类型替换才能判断 null。
- 构造参数涉及 157 个枚举所有者和 621 个声明值。按所有者和修订版枚举，分测可选参数的 null 与省略。不能假定所有枚举值在每个组件中都可到达。
- 1,149 个函数中，755 个返回 `void`，148 个返回 `Widget`，24 个返回 `Widget?`。分别记录参数、返回子树、null、副作用与重入。仅凭存在函数无法得出结果。
- 数值保留量纲和条件，测试边界及其两侧。浮点类型可接收非有限值时，分别检查条件与后续布局、绘制。字符串和集合测试空、单项、重复、缺失及重排。

## 从参数追踪到字段

将解析后的参数和字段标识连接成有向图。加入字段初始化参数、父级转发、重定向目标和构造初始化赋值。嵌套构造调用把实参与 `correspondingParameter` 关联。未改变的单个标识符可传递值。表达式仅证明依赖。每次遍历每个形参只访问一次。在普通方法调用、回调、对象变更和原生边界停止。不推断可达性或执行结果。

只计入首个匹配行。已登记字段可有多个接收类型。它提供线索，无法证明运行时出现了某个接收类型。

| 证据 | 参数 | 后续检查 |
|---|---|---|
| 接收名称 | 4,552 | 比较存储字段、写入与读取访问器 |
| 经 `super` 到登记声明字段 | 283 | 检查重写 |
| 其他直接传入登记字段 | 199 | `Radius.circular` 同时传给两轴 |
| 到达登记字段的表达式依赖 | 168 | `Rect.fromCircle` 需要圆心和半径 |
| 到达其他字段 | 7,404 | 检查内容、状态、布局、行为或资源用途 |
| 未到字段，有本地断言 | 34 | 检查其余方法体和原生调用 |
| 其他引用或转发 | 323 | 检查普通调用、赋值与捕获 |
| 无匹配用途 | 5 | 逐项检查下列例外 |

5 个例外为范围外 [`BitField` 变体](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart)的 3 个参数、已弃用的 [`YearPicker.initialDate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart) 及 [IO 上下文菜单](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart)构造函数的 `child`。年份选择器注明旧值无效果。其余限定在确切的源码标识内。

## 断言和异常证据

按所属声明收集分析器断言与抛出节点，包含闭包。全部 5,811 个断言中，998 个属于快照中的 468 个构造函数。有 614 种不同条件文本。882 个初始化断言中有 881 个、116 个语句断言中有 44 个直接引用本地参数。检查也可能依赖字段、上下文或平台。调试断言无法确定发布行为。

| 库 | 构造函数 | `assert` | `throw` | 本地 | 转发 | 表达式 | 无关联 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| animation | 46 | 18 | 0 | 12 | 1 | 0 | 79 |
| cupertino | 101 | 108 | 0 | 126 | 9 | 1 | 878 |
| dart:ui | 136 | 48 | 14 | 47 | 10 | 31 | 305 |
| foundation | 68 | 17 | 1 | 13 | 22 | 0 | 204 |
| gestures | 85 | 23 | 0 | 27 | 5 | 2 | 451 |
| material | 423 | 309 | 2 | 491 | 14 | 1 | 4,699 |
| painting | 132 | 57 | 0 | 54 | 13 | 4 | 345 |
| physics | 12 | 8 | 0 | 13 | 0 | 0 | 33 |
| rendering | 208 | 77 | 0 | 80 | 7 | 0 | 596 |
| scheduler | 4 | 2 | 0 | 0 | 0 | 0 | 3 |
| semantics | 21 | 25 | 0 | 30 | 1 | 0 | 114 |
| services | 102 | 21 | 3 | 13 | 1 | 6 | 238 |
| web | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| widget_previews | 6 | 0 | 0 | 0 | 0 | 0 | 14 |
| widgets | 787 | 285 | 39 | 346 | 127 | 11 | 3,491 |
| Σ | 2,132 | 998 | 59 | 1,252 | 210 | 56 | 11,450 |

末 4 列按首次找到条件证据的阶段划分参数。依次看直接引用、原值转发和表达式依赖。其余 11,450 个没有此类关联。取值仍可能受写入访问器、渲染器、嵌套对象、运行时数据、方法调用或平台契约限制。

618 个抛出表达式中，59 个出现在快照的 39 个构造函数内。其中 10 个位于断言内。其余 49 个包括 27 个 `UnsupportedError`、11 个 `ArgumentError`、6 个 `Exception`、3 个 `FlutterError` 和 2 个 `StateError`。包含桌面及平台专用代码。保留外围分支与调用路径。计数无法预测调用时是否抛出异常。

## 边界验证流程

每个[边界用例](flutter-boundaries.md)都保留具体构造函数、参数省略情况、实际目标、其余参数值和出现差异的阶段。有效邻值与无效输入分开。分别报告编译错误、调试断言失败、抛出错误、平台限制和意外图像。无结果时保持未确认。
