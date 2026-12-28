[English](../en/flutter-arguments.md) | 简体中文 | [한국어](../ko/flutter-arguments.md)

# Flutter 声明与参数查询

[逐位置默认值、空值核查与值域](flutter-input-paths.md)

[按名称查找组件](flutter-widget-lookup.md) · [追踪输入](flutter-widget-counts.md) · [查询案例](flutter-widget-comparisons.md)

[取值与传递](flutter-values.md) · [设置器和带检查的读取](flutter-argument-access.md) · [枚举](flutter-enums.md) · [遗漏的构造函数](flutter-construction.md) · [场景](flutter-argument-cases.md)

先查声明库。例如在 [Material A–C](flutter-args-material-a-c.md) 查找 `AlertDialog.adaptive`，读取 `n insetPadding EdgeInsets →∅`。调用者可省略该命名参数。显式空值不符合调用类型。目标接受省略且没有默认表达式。预测内边距前继续查看[实际生效路径](flutter-values.md)。

## 查找声明

使用[文件清单](flutter-areas.md)的来源组。按声明类型或顶层名称不区分大小写排序。`rendering 1` 截至 `RenderDecoratedSliver`，`rendering 2` 从 `RenderEditable` 开始。参数列包含构造参数。默认表达式在追踪传递之后统计。检查包含无参数的行。

| 组 | 声明 | 参数 | 构造参数 | 默认表达式 | `assert` | `throw` |
| --- | --- | --- | --- | --- | --- | --- |
| [`cupertino`](flutter-args-cupertino.md) | 303 | 1312 | 1014 | 321 | 127 | 2 |
| [`dart:ui`](flutter-args-dart-ui.md) | 526 | 1026 | 393 | 165 | 89 | 36 |
| [`foundation`](flutter-args-foundation.md) | 284 | 497 | 239 | 128 | 70 | 18 |
| [`gestures`](flutter-args-gestures.md) | 332 | 771 | 485 | 332 | 101 | 3 |
| [`material A–C`](flutter-args-material-a-c.md) | 271 | 1819 | 1295 | 176 | 81 | 0 |
| [`material D–I`](flutter-args-material-d-i.md) | 383 | 2126 | 1346 | 198 | 141 | 8 |
| [`material J–R`](flutter-args-material-j-r.md) | 407 | 1812 | 1035 | 224 | 133 | 3 |
| [`material S`](flutter-args-material-s.md) | 223 | 1352 | 798 | 154 | 100 | 5 |
| [`material T–Z`](flutter-args-material-t-z.md) | 198 | 1141 | 731 | 101 | 63 | 4 |
| [`animation · physics · scheduler · semantics · web · widget_previews`](flutter-args-others.md) | 397 | 550 | 300 | 65 | 171 | 17 |
| [`painting`](flutter-args-painting.md) | 725 | 1400 | 416 | 264 | 201 | 10 |
| [`rendering 1`](flutter-args-rendering-1.md) | 538 | 743 | 212 | 74 | 229 | 31 |
| [`rendering 2`](flutter-args-rendering-2.md) | 951 | 1480 | 471 | 219 | 491 | 17 |
| [`services`](flutter-args-services.md) | 529 | 738 | 258 | 99 | 133 | 31 |
| [`widgets A–D`](flutter-args-widgets-a-d.md) | 570 | 1131 | 706 | 178 | 153 | 29 |
| [`widgets E–K`](flutter-args-widgets-e-k.md) | 505 | 1307 | 921 | 285 | 192 | 13 |
| [`widgets L–P`](flutter-args-widgets-l-p.md) | 657 | 1391 | 691 | 251 | 224 | 16 |
| [`widgets Q–S`](flutter-args-widgets-q-s.md) | 1018 | 1974 | 1141 | 308 | 348 | 39 |
| [`widgets T–Z`](flutter-args-widgets-t-z.md) | 551 | 1053 | 516 | 134 | 144 | 43 |
| Σ | 9368 | 23623 | 12968 | 3676 | 3191 | 325 |

## 行的读法

| 标记 | 含义 |
| --- | --- |
| `L340C3` | 含注解的声明起点第 340 行第 3 列。每个文件和类型组的首个声明链接到确切的 SDK 版本。遇到新链接之前继续在同一文件中查找。 |
| `C` · `F` · `M` · `T` · `S` | 生成式构造函数、工厂、方法、顶层函数和库设置器。各有 1990、142、7101、133、2 个。[成员设置器](flutter-callables.md)另行表示。 |
| `a` · `x` · `s` · `p` · `t` · `d` · `u` | 类别列后缀表示抽象、外部、静态方法、受保护、测试可见、已弃用、类型在所选导出之外。继承限制与目标可用性另查。 |
| `N` · `P` · `n` · `p` | 必需命名 2632 个，必需位置 7498 个，可选命名 13358 个，可选位置 135 个。先读名称再读解析类型。只有命名参数的名称是调用标签。后缀 `d` 标记 179 个直接弃用的参数。 |
| `F001` … `F334` | 展开显示后附[回调签名 ID](flutter-signatures.md)。前面的别名记录原类型名称。类类型的别名在显示后的括号内。合并前比较来源和泛型实参。 |
| `=` · `↑=` · `→=` | 本声明、父类参数或工厂目标的默认表达式。读取常量摘要。`fn` 表示函数，`type` 表示类型字面量。标量中的 `→` 从符号名指向结果。`U+000A` 表示换行符。 |
| `↑∅` · `→∅` · `?` | 追溯到父类参数或工厂目标仍无默认表达式。单独的尾随 `?` 表示需看具体实现。紧贴类型的 `?` 属于类型。无标记的普通可选参数此处隐含空值。 |
| `a` · `t` · `!` · `+` | 检查列中表示断言、抛出异常、嵌套在断言中、到最近可调用声明的祖先路径上存在函数表达式。顶层函数体也可能提供该表达式。检查实际控制流。后缀给出行列。 |
| — | 该列无记录参数或局部检查。后续设置器、构建器或平台边界仍可限制取值。 |

## 复现分组

原列表中 12276 个类型显示与解析结果相同。另有 10752 个没有 `type` 键，其中有 8299 个字段形参和 2453 个父类形参。595 个显示不同的参数中，476 个有解析别名，另有 20 个函数类型和 99 个其他类型，涉及导入前缀或泛型展开等。分别保留原始显示和解析显示。命名标志与必填标志全部相同。539 个字段形参的存储名称带有调用标签省略的前导下划线。采用分析器标签，如 [`startHandle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L745)。

1. 在 [`e0b3531b5`](https://github.com/de-novo/dui/tree/e0b3531b512c51ec42b6032ac60c48cf3f1a85b0) 使用[采集器及固定版本](flutter-declarations.md)。选取含 `attributes.parameters` 的全部快照记录，包含空列表。645 个文件中的 9368 条记录有 7508 条含输入、1860 条无输入。移动端结论排除 `web` 的 23 条和 `widget_previews` 的 13 条。另按导出、实现选择、宿主支持与[分析器限制](flutter-index.md)筛选。
2. 使用文件、声明起点和槽位顺序。9323 个不同路径拆成 9358 个文件路径对。最后 10 处分拆来自一元和二元减号。用 Dart 3.14.4 的 analyzer 14.8.0 对 714 个单元重新求形参元素。核对所属声明、标记、名称、类别、必填状态与显示类型。先应用 [Dart 参数](https://dart.dev/language/functions)和[重定向](https://dart.dev/tools/diagnostics/default_value_in_redirecting_factory_constructor)规则再解析默认值。
3. 只对目标参数的默认表达式查询 `computeConstantValue`。本快照全部 3676 处表达式的 `hasKnownValue` 为真。原始值 2176 个、含枚举的构造对象 1354 个、列表 65 个、映射 7 个、集合 3 个、函数引用 64 个、类型字面量 6 个、显式空值 1 个。保留具名对象引用。摘要省略实现字段，无法预测执行、当前环境或生效主题。
4. 对相同声明应用[局部检查遍历](flutter-checks.md)。1817 个声明包含检查。3191 处断言中有 43 处嵌套在另一断言内，325 处抛出异常中有 166 处位于断言内。按声明和位置分组。分别验证启用断言的路径和普通异常路径。保留无参数行中的 509 处断言和 52 处抛出异常。

这些表为固定版本的采集器建立索引。继承访问、外部库、[独立 UI 包](flutter-packages.md)、生效状态与运行时事实需另取证。把所选值追踪到[模型对照](flutter-traces.md)，未观测输出保持未验证。
