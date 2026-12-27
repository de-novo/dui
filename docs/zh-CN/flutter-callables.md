[English](../en/flutter-callables.md) | 简体中文 | [한국어](../ko/flutter-callables.md)

# Flutter 回调参数及结果

[签名索引](flutter-signatures.md) · [结果案例](flutter-callback-scenarios.md) · [参数流](flutter-values.md) · [构造检查](flutter-checks.md) · [转换](flutter-transitions.md)

使用 Flutter 3.50.4、Dart 3.14.4 和 analyzer 14.8.0 的[声明基准](flutter-declarations.md)。对记录的 23,623 个位置逐项匹配解析元素和声明，再递归遍历函数参数、返回类型、记录字段与类型参数。保留元素身份、别名身份、泛型绑定、可空性及命名形式。本次遍历没有无效或深度截断类型。SDK 解析限制仍适用。

## 参数直接类型

| 分析器类别 | 构造函数 | 其他记录位置 | 合计 |
| --- | --- | --- | --- |
| `class` | 10551 | 9468 | 20019 |
| `enum` | 1192 | 636 | 1828 |
| `callback` | 1149 | 384 | 1533 |
| `generic` | 68 | 151 | 219 |
| `dynamic` | 7 | 15 | 22 |
| `record` | 1 | 0 | 1 |
| `void` | 0 | 1 | 1 |
| Σ | 12,968 | 10,655 | 23,623 |

两个库设置器在此贡献两个位置，无直接回调。成员设置器在快照中无此参数列表，单独检查其 571 个输入。[`RawFloatingCursorPoint.startLocation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L992) 的记录保留偏移量和文本位置顺序及外层可空性。[`void` 输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/popup_menu.dart#L162) 是分隔项匹配检查。均非回调。

另有五个类位置使用 [`Function`](https://api.dart.dev/dart-core/Function-class.html) 或 `Function?`，包括 `PluginUtilities.getCallbackHandle`，以及 `SynchronousFuture` 和 `TickerFuture` 的 `catchError` 与 `then` 错误处理函数。声明无法确定具体调用形状。含 `call` 方法的自定义对象也需单独解析成员及调用证据。

## 必填性、可空性及命名

| 范围 | 位置 | 必填 | 可空 | 两者 | 有别名 | 显示 | 别名名称 | 别名 ID | 声明 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 构造函数 | 1149 | 218 | 956 | 78 | 1127 | 239 | 223 | 224 | 452 |
| 方法 | 350 | 287 | 85 | 23 | 321 | 97 | 73 | 73 | 319 |
| 顶层函数 | 34 | 15 | 18 | 0 | 31 | 22 | 18 | 18 | 25 |
| 记录输入 | 1533 | 520 | 1059 | 101 | 1479 | 321 | 276 | 278 | 796 |
| 另计成员设置器 | 69 | 69 | 65 | 65 | 69 | 21 | 23 | 23 | 69 |

分两层阅读[必填性](https://dart.dev/language/functions)。构造函数有 78 个位置必填且可空，53 个为可选命名且不可空。仅一处为可选位置回调。1,149 个构造回调内部有 1,131 个必填位置参数、36 个必填命名参数和 24 个可选命名参数。必填回调本身也能接受可空输入并返回可空结果。

| 范围 | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 含命名参数 | 含可选参数 | 含可空参数 | 可空结果 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 构造函数 | 348 | 535 | 183 | 51 | 24 | 7 | 1 | 21 | 9 | 128 | 102 |
| 方法 | 108 | 168 | 48 | 16 | 9 | 0 | 1 | 22 | 18 | 57 | 13 |
| 顶层函数 | 2 | 17 | 11 | 3 | 1 | 0 | 0 | 1 | 1 | 7 | 0 |
| 记录输入 | 458 | 720 | 242 | 70 | 34 | 7 | 2 | 44 | 28 | 192 | 115 |
| 另计成员设置器 | 40 | 25 | 2 | 2 | 0 | 0 | 0 | 0 | 0 | 2 | 1 |

数字列按声明参数个数统计回调位置。最后四项可重叠。记录输入中 115 个结果可空，其中 77 个外层函数也可空。其余 38 个回调不可空但返回值可空。构造子集的 102 个分成 72 和 30。

## 返回形式与嵌套

| 结果 | 构造函数 | 方法 | 顶层函数 | 记录输入 | 另计成员设置器 |
| --- | --- | --- | --- | --- | --- |
| `void` | 755 | 188 | 7 | 950 | 59 |
| `Widget` | 172 | 22 | 16 | 210 | 0 |
| `bool` | 49 | 34 | 2 | 85 | 4 |
| `int` | 23 | 7 | 1 | 31 | 0 |
| `double` | 18 | 3 | 0 | 21 | 1 |
| `String` | 17 | 1 | 0 | 18 | 0 |
| `Color` | 1 | 0 | 0 | 1 | 0 |
| `Future` | 13 | 42 | 1 | 56 | 0 |
| `FutureOr` | 6 | 8 | 4 | 18 | 0 |
| `Iterable` | 6 | 8 | 0 | 14 | 0 |
| `List` | 10 | 0 | 0 | 10 | 0 |
| `other` | 79 | 37 | 3 | 119 | 5 |

按外层返回名称分组，含可空结果。`other` 包含路由、语言环境、几何、枚举决策与类型参数。210 个组件结果中有 24 个可空。56 个异步结果中有 2 个允许异步对象本身为空。完成值可空、异步对象为空、出错及等待中的计算有不同后果。[`FutureOr`](https://api.dart.dev/dart-async/FutureOr-class.html) 可同步返回或通过异步对象返回。`void` 结果无法证明有无副作用或异步工作。

23,623 个输入中有 1,575 次函数类型出现。区分 1,533 个根、其中嵌套的 34 个及映射类型中的 8 个。仅构造函数中，17 个根签名包含 18 个嵌套函数。记录的输入中仅 [`WidgetsApp.pageRouteBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L256) 的函数本身为泛型。在调用处绑定类型参数，区分传入的内部构建器与返回的页面路由。

| 映射输入 | 解析显示 |
| --- | --- |
| [`cupertino.CupertinoApp.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L163) | `Map<String, Widget Function(BuildContext)>` |
| [`cupertino.CupertinoTabView.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/tab_view.dart#L51) | `Map<String, Widget Function(BuildContext)>?` |
| [`material.MaterialApp.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L232) | `Map<String, Widget Function(BuildContext)>` |
| [`semantics.SemanticsProperties.new.customSemanticsActions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1802) | `Map<CustomSemanticsAction, void Function()>?` |
| [`widgets.WidgetsApp.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L348) | `Map<String, Widget Function(BuildContext)>` |
| [`widgets.SliverSemantics.new.customSemanticsActions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4503) | `Map<CustomSemanticsAction, void Function()>?` |
| [`widgets.Semantics.new.customSemanticsActions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7892) | `Map<CustomSemanticsAction, void Function()>?` |
| [`widgets.CallbackShortcuts.new.bindings`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L1179) | `Map<ShortcutActivator, void Function()>` |

## 别名身份及其他声明


比较替换后的签名前，按声明身份关联[类型别名](https://dart.dev/language/typedefs)。276 个名称对应 278 个元素。[开发者时间线别名](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/timeline.dart#L97) 源自已盘点别名集之外。两对重名解释名称与元素数量之差。

- [Material 的 `RefreshCallback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/refresh_indicator.dart#L41) 与 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/refresh.dart#L226) 均无参数且返回 `Future<void>`。各控件的就绪、布局和完成条件独立。
- [引擎的 `ImageDecoderCallback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2274) 接受图像并返回 `void`。[绘制别名](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L208) 接受不可变缓冲区及可选目标尺寸函数，返回 `Future<Codec>`。仅按名称匹配可能颠倒数据流向。

另计直接函数类型的 773 个字段、9 个变量、95 个读取器结果、12 个方法结果及 346 个别名中的 328 个。这 1,217 个声明形状内另含 41 次函数。还有七个其他字段与两个读取器结果含嵌套函数。单独声明形状清点共 1,267 次。同一回调可能跨越这些位置，不得相加作为事件数。

转换时分开保留引用、触发、条件、载荷结构、结果通道、效果证据与失效。支持的目标见[模型审查](flutter-model.md)。未知应用闭包保留为未解析。声明不能提供观测值、重建、帧或验证结论。
