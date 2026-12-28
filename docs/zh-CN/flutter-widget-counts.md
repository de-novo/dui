[English](../en/flutter-widget-counts.md) | 简体中文 | [한국어](../ko/flutter-widget-counts.md)

# Flutter 组件统计与查询示例

[逐项对照并跟踪接收字段](flutter-widget-roles.md)

[组件查询](flutter-widget-lookup.md) · [统计与示例](flutter-widget-counts.md) · [转发输入](flutter-widget-paths.md) · [名称例外](flutter-widget-exceptions.md) · [对照](flutter-widget-comparisons.md)

使用 [dui `c30958aa1`](https://github.com/de-novo/dui/tree/c30958aa1a0b253dc868b5c3e009c7767ab17cb0) 的[公开组件清单](flutter-widget-catalog.md)与[原控件键](flutter-bindings.md)。在 [SDK 基准](flutter-declarations.md)中解析声明。查询表中 `544` 个导出具体组件类各出现一次。另查[独立包](flutter-packages.md)、[移动适用范围](flutter-mobile-scope.md)与项目子类。

## 从名称到检查

- [`TextField`](flutter-widget-lookup.md#textfield) · 从 [C13](flutter-scenarios.md#case-c13) 开始。[构造](flutter-args-material-t-z.md#args-textfield)有 `72` 个输入，无必需参数。有 `22` 个默认表达式、`9` 个直接回调、`8` 个本地检查及 `20` 个同名样式接收路径。核查受控编辑时查看[状态](flutter-state-index.md#state-textfield)、[格式化](flutter-formatting.md)及[无障碍结果](flutter-effect-scenarios.md)。
- [`SearchAnchor`](flutter-widget-lookup.md#searchanchor) · [两个构造](flutter-args-material-s.md#args-searchanchor)共 `76` 个位置。两者均要求 `suggestionsBuilder`，无名构造还要求 `builder`。输入框用 [C15](flutter-scenarios.md#case-c15)，打开的视图用 [C16](flutter-scenarios.md#case-c16)。两种外观键选择同一所有者的视图。
- [`CupertinoDatePicker`](flutter-widget-lookup.md#cupertinodatepicker) · [必需回调](flutter-args-cupertino.md#args-cupertinodatepicker)无法决定模式。四个创建位置对应[三种状态类型](flutter-state-index.md#state-cupertinodatepicker)。在 [C37](flutter-scenarios.md#case-c37) 核查区域、允许范围、选中组件和接受值。
- [`SelectableRegionSelectionStatusScope`](flutter-widget-lookup.md#selectableregionselectionstatusscope) · 集合中唯一无公开构造的类。在提供者下查看[查询方法](flutter-args-widgets-q-s.md#args-selectableregionselectionstatusscope)。位置数为零无法说明选择行为。

## 核对集合

解析导出后按类标识分组。公开显式构造按声明所有者计数。工厂重定向另记。`C` 与 `W` 按场景族划分同一组件总计，`+` 在总计之外。控件键是标准化 `new` 后在类表或构造表中完全匹配该构造的拼写。

| 集合 | 所有者 | 官方索引 | 有状态 | 构造 | 工厂 | 控件键 | 输入 | 检查 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 297 | 109 | 117 | 368 | 7 | 12 | 2907 | 210 |
| material | 189 | 47 | 74 | 240 | 3 | 156 | 3657 | 262 |
| cupertino | 58 | 47 | 38 | 81 | 0 | 60 | 904 | 103 |
| Σ | 544 | 203 | 229 | 689 | 10 | 228 | 7468 | 575 |
| C | 173 | 87 | 97 | 239 | 4 | 228 | 3971 | 356 |
| W | 371 | 116 | 132 | 450 | 6 | 0 | 3497 | 219 |
| + | 7 | 0 | 0 | 7 | 0 | 7 | 58 | 4 |

类表的 `186` 个控件键解析到 `180` 个所有者，含 `179` 个类名、`5` 个构造拼写和 `2` 个外观。`173` 个具体组件所有者关联 `82` 个控件案例中的 `80` 个。[C55](flutter-scenarios.md#case-c55) 与 [C64](flutter-scenarios.md#case-c64) 涉及描述对象。其余 `371` 个组件所有者对应 `55` 个案例。检查控件所有者中[未匹配的 `11` 个构造](flutter-bindings.md)。未绑定类也可能有样式路径或独立证据。

## 省略与检查

| 集合 | 必需 | 本地 | 父类 | 目标 | 无表达式 | 回调 | 枚举 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 463 | 722 | 112 | 4 | 1606 | 412 | 363 |
| material | 316 | 592 | 9 | 6 | 2734 | 380 | 265 |
| cupertino | 112 | 283 | 0 | 0 | 509 | 104 | 72 |
| Σ | 891 | 1597 | 121 | 10 | 4849 | 896 | 700 |
| C | 286 | 828 | 4 | 6 | 2847 | 397 | 330 |
| W | 605 | 769 | 117 | 4 | 2002 | 499 | 370 |
| + | 10 | 18 | 0 | 0 | 30 | 3 | 7 |

- 必需输入 `891` 个中有 `114` 个类型可空。单独核对提供与可空性。可选输入中 `1,728` 个有默认表达式。其余 `4,849` 个包括本地省略 `3,551` 个、转发至无默认值的父类形参 `1,217` 个和重定向至无默认值的目标 `81` 个。保留调用侧接受的类型，特别是目标可空但[调用侧不可空的三个标签](flutter-values.md)。
- 直接函数类型对应 `233` 个所有者的 `896` 个位置与[解析签名 `191` 个](flutter-signatures.md)。另计集合内回调和返回的回调。直接[枚举](flutter-enums.md)位置 `700` 个。它们可能跨越状态、布局与行为。
- 有 `569` 个断言和 `6` 处显式抛出。本范围内的抛出均在 [`GestureDetector`](flutter-args-widgets-e-k.md#args-gesturedetector)、[`SliverList`](flutter-args-widgets-q-s.md#args-sliverlist) 或 [`Table`](flutter-args-widgets-t-z.md#args-table) 的断言内。采用[本地检查规则](flutter-checks.md)。零仍需核查继承条件、辅助调用与平台错误。

## 构造位置与样式路径

| 集合 | 同名 | 父类 | 直接 | 表达式 | 其他字段 | 其他使用 | 无引用 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 718 | 91 | 25 | 62 | 1999 | 11 | 1 |
| material | 1664 | 45 | 67 | 19 | 1854 | 7 | 1 |
| cupertino | 301 | 4 | 16 | 8 | 575 | 0 | 0 |
| Σ | 2683 | 140 | 108 | 89 | 4428 | 18 | 2 |
| C | 1801 | 40 | 68 | 17 | 2037 | 7 | 1 |
| W | 882 | 100 | 40 | 72 | 2391 | 11 | 1 |
| + | 27 | 0 | 0 | 0 | 31 | 0 | 0 |

应用[有序字段核查](flutter-values.md)。同名键拼接声明库、接收类与调用标签，去除构造名。按类声明标识排除同名对象。`7,468` 个位置对应 `5,702` 种不同拼写。每次观测保留构造名以还原不同默认值与依赖。

| 集合 | 关联 | 组合 | `noWrites` | 未转换 | 合计 |
| --- | --- | --- | --- | --- | --- |
| 同名位置 | 2141 | 141 | 46 | 355 | 2683 |
| 这些类的全部接收路径 | 1542 | 116 | 30 | 273 | 1961 |

- 首行 `2,683` 个位置匹配 `1,948` 种拼写，其中 `2,551` 个位置到达同名字段，`132` 个匹配取值。第二行是 `363` 个组件类的 `1,961` 条接收路径，含无同名参数的 `13` 条。见[双向对照](flutter-widget-exceptions.md)。
- 其余 `4,785` 个不同名位置中，[`337` 个到达已登记字段](flutter-widget-paths.md)。到达其他字段的 `4,428` 个位置按使用者区分状态、内容、事件、标识等作用，其中 `872` 个为直接函数类型。检查未记录字段的[最后 `20` 个](flutter-widget-exceptions.md)。缺少同名样式路径的输入数无法决定样式缺口数量。

未执行应用。判定行为、渲染或支持时采用[独立对照计划](flutter-host-scenarios.md)和[模型检查](flutter-traces.md)。
