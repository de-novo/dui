[English](../en/flutter-declarations.md) | 简体中文 | [한국어](../ko/flutter-declarations.md)

# Flutter 声明及其实际所有者

按[样例证据](flutter-fixtures.md)追踪 905 条路径。先查[有标签或输入的 474 条](flutter-fixture-cases.md)或[需追查 SDK 的 431 条](flutter-fixture-followup.md)。

[索引核对](flutter-index.md)追踪 API 页面、继承读取、写入和生成名称。

[值复核](flutter-values.md)区分重定向工厂和无方法体声明。其余 8,304 个可选参数中，142 个需追踪目标构造函数，127 个需查找实现。

在 [e5bb9ca82](https://github.com/de-novo/dui/tree/e5bb9ca8248160234433312a6c603f4bb4cad820)，[矩阵](../../rules/support-matrix.v1.json)中的 3,740 条 Flutter 路径都找到了源码位置。797 个接收类型对应 3,678 个不同目标。路径可以指向只写成员、继承的读取成员或静态成员。同时保留应用写出的接收类型和实际读取的成员。

## 复核方法

使用[审计快照](flutter-audit.md)、Flutter 3.50.4、Dart 3.14.4 和 analyzer 14.8.0。用[工作区依赖](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock)和发行版 `sky_engine` 映射解析 695 个框架文件与 19 个 `dart:ui` 文件。按文件和含注解的声明起点连接。读取公开入口库的 `exportNamespace` 与接收类型的 `interfaceMembers`。隐式访问器追溯到字段。区分写入、读取和显式构造函数。

| 检查 | 结果 | 含义 |
|---|---|---|
| 源码关联 | 35,266 + 12,398 = 47,664 | 声明与参数记录。无未匹配标识。 |
| 13 个库 + `dart:ui` | 6,572 → 2,974 | 导出条目 → 不同目标。范围内 2,945 个，依赖和 SDK 库 29 个。 |
| 导出的名称或所有者 | 46,852 / 47,664 | 812 条在这些命名空间外，包括 2,359 条类型记录中的 91 条和 2,132 个构造函数中的 62 个。 |
| 访问限制 | 696 | 导出声明中仅受保护 595 条，仅测试可见 72 条，两者都有 29 条。核对调用库。 |
| 写入参数 | 571 | 成员写入参数的类型记录在写入成员上，另计于 23,623 个调用参数之外。554 个所有者已导出。 |

695 个框架文件与[固定修订版](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/pubspec.yaml)逐字节一致。出现 0 个错误和 247 个警告。发行版将 `dart:nativewrappers` 映射到 `_empty.dart`，`dart:ui` 中留下 237 个错误。另一次仅在内存中映射到同一 Dart SDK 的 `nativewrappers.dart` 后出现 0 个错误。导出、成员及参数记录逐字节相同，但 29 个上级类型列表和 36 个父构造函数目标发生变化。保留原始诊断。原生连接与设备行为未确认。

## 读写路径

先找实例读取，再找只写成员，最后找静态声明。3,731 个实例读取中，308 个还具有公开写入。追踪赋值时保留两者。

| 访问 | 路径 | 依据 |
|---|---|---|
| 本地读取 | 3,645 | 2,998 个字段 + 647 个读取访问器 |
| 继承读取 | 85 | 35 个字段 + 50 个读取访问器 |
| 扩展类型 | 1 | `rendering.BaselineOffset.offset` |
| 只写 | 1 | `rendering.RenderTransform.transform` |
| 静态 | 8 | 6 个字段 + 2 个读取访问器 |

原先的 80 个间接名称对应 79 个继承读取和 1 个扩展类型表示。另有 6 个名称有本地写入但继承读取。[3 种弧线补间](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart)的 `begin` 和 `end` 追溯到 `Tween`。`painting.NetworkImage.scale` 的导出接口和 2 个内部实现共用路径。公开对照仅计接口。

## 调用方可传入的值

Dart [3.12 及以上](https://dart.dev/language/constructors)会为初始化私有字段的具名参数公开名称。570 个带下划线的名称中，539 个在调用处改变，31 个是位置参数。在构造函数内按名称或位置序号比较。仅为对照原路径审计，两类都用分析器名称。不可统一移除标识符的下划线。

| 路径结果 | 源码拼写 | 分析器名称 | 同字段已确认 |
|---|---|---|---|
| 目标 | 3,016 | 3,122 | 2,721 |
| `unconverted` | 886 | 1,052 | 701 |
| `bundles` | 308 | 311 | 212 |
| `noWrites` | 58 | 67 | 55 |
| 无接收路径 | 8,700 | 8,416 | 6,013 |

末列要求已导出所有者的接收成员与 `this` 或 `super` 链末端字段相同。私有存储字段与公开计算访问器可能不同。例如从 [`ColorScheme.primaryContainer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart) 的公开名称追踪到私有存储和访问器后备值。4,552 个名称匹配中有 863 个缺少这一同一性证据，包括 2 个内部 `NetworkImage` 参数。

| 库 | 参数 | 目标 | `unconverted` | `bundles` + `noWrites` | 缺路径 | 其中所有者未导出 |
| --- | --- | --- | --- | --- | --- | --- |
| animation | 92 | 0 | 5 | 0 | 87 | 0 |
| cupertino | 1014 | 273 | 60 | 17 | 664 | 0 |
| dart:ui | 393 | 2 | 93 | 0 | 298 | 0 |
| foundation | 239 | 0 | 7 | 0 | 232 | 6 |
| gestures | 485 | 0 | 12 | 0 | 473 | 0 |
| material | 5205 | 1997 | 482 | 282 | 2444 | 0 |
| painting | 416 | 70 | 118 | 5 | 223 | 8 |
| physics | 46 | 0 | 0 | 0 | 46 | 0 |
| rendering | 683 | 171 | 81 | 12 | 419 | 0 |
| scheduler | 3 | 0 | 0 | 0 | 3 | 0 |
| semantics | 145 | 0 | 0 | 0 | 145 | 0 |
| services | 258 | 11 | 17 | 0 | 230 | 0 |
| widget_previews | 14 | 0 | 0 | 0 | 14 | 0 |
| widgets | 3975 | 598 | 177 | 62 | 3138 | 192 |
| Σ | 12968 | 3122 | 1052 | 378 | 8416 | 206 |

8,416 次出现对应 7,066 种接收拼写。其中直接初始化字段 4,389 个，转给父级 2,436 个，其他参数 1,591 个。按类型分为函数 1,128 个、枚举 547 个、其他 6,741 个。推断视觉值前先区分构建回调和操作回调。

2,436 个父级转发参数中，283 个落在已登记字段。按声明所有者计有 126 个目标、126 个原因、15 个组合和 16 个 `noWrites`。其中 282 个接收类型也读取同一字段。单独检查 `DiagnosticableTreeNode.style` 的重写。其余 8,133 个在这两项检查中未确认登记路径。初始化表达式、工厂、回调与间接读取仍需各自的证据。

## 省略参数

先看 `isRequired`。可选参数优先取本地默认表达式，否则沿 `superConstructorParameter` 找到首个指定默认值。区分 null、缺失表达式和构造后的有效值。

| 类别 | 调用参数 | 构造参数 | 无接收路径的构造参数 |
|---|---|---|---|
| 必需 | 10,130 | 2,479 | 1,981 |
| 本地表达式 | 3,130 | 2,647 | 1,609 |
| 继承表达式 | 499 | 499 | 490 |
| 转发，隐式 null | 1,560 | 1,560 | 1,530 |
| 其他可选参数，无本地表达式 | 8,304 | 5,783 | 2,806 |

3,130 个本地和 499 个继承表达式都返回了分析器常量对象。仅 1 个本地表达式显式给出 null，即 `LongPressGestureRecognizer.postAcceptSlopTolerance`。其中 95 个本地表达式位于父级转发参数。[`ListView.reverse`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart) 继承 false。`TextField.decoration` 默认为对象。常量类型和源码拼写都不能确定应用主题后的结果。

## 905 条原因记录留下的判断

将[登记表](../../rules/input/native-inputs/flutter.v1.json)与 `separateRules` 及 316 个[周边条件用例](../../fixtures/native-surroundings/flutter.json)中的 `proves` 名称精确对照。两列证据有重叠。仅统计登记和用例引用。

| 原因 | 路径 | `separateRules` | `proves` | 后续证据 |
| --- | --- | --- | --- | --- |
| `surroundings` | 291 | 216 | 291 | 据视图边距及后代上下文解析 `SafeArea.top`。 |
| `not-visual` | 275 | 0 | 0 | `Text.data` 保留为内容，`RenderBox.size` 保留为观测布局。 |
| `element` | 131 | 0 | 0 | 改变 `Switch.materialTapTargetSize`，分测命中和绘制区域。 |
| `component` | 120 | 0 | 0 | 将 `Gradient.colors` 与色标、方向和外层绘制组合。 |
| `context` | 87 | 2 | 7 | `ShaderMask.shaderCallback` 需要实际边界和返回的着色器。 |
| `resource` | 1 | 0 | 0 | 分记 `RenderImage.image` 的标识、解码、帧和失败。 |

218 条独立规则使用 63 种设置，全部包含在匹配的 298 个用例名称中。规则外的 687 条中，80 条也出现在该用例文件，607 条没有。这 218 条路径和 218 个组合互不重叠。逐例检查其他内容、绘制和控件路径。此次未运行用例。

## 应用于场景

- [C08](flutter-scenarios.md) · [`Switch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart) 必须提供 `value` 和可为 null 的 `onChanged`。两者均无样式路径。回调为 null 时禁用交互。调用回调仅为提议，需等待父级提交。
- C13 · [`TextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart) 直接连接 `cursorWidth`。在控制器上追踪选择与合成范围，另行解析 `enabled`，对照获得焦点时可编辑的光标。
- C20 · [`LinearProgressIndicator`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart) 继承 `valueColor`。`trackGap` 归入元素原因。`value` 和 `semanticsValue` 没有接收路径。固定时钟，分别比较 null 与 0。

`completeStyleCount` 保持 null。此次审计确认源码标识和默认表达式。值转换、可见结果与转换验证各需独立证据。
