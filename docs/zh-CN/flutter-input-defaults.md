[English](../en/flutter-input-defaults.md) | 简体中文 | [한국어](../ko/flutter-input-defaults.md)

# Flutter 省略、默认值与空值

[位置查询](flutter-input-paths.md) · [取值核查](flutter-input-probes.md) · [断言](flutter-checks.md) · [省略参数与接收方选择](flutter-omitted-inputs.md)

[dui `756beee0e`](https://github.com/de-novo/dui/tree/756beee0ef1d747d103c7885ea95736e0f1b4133) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

先确定调用者能提供什么，再追踪实际默认值来源、接收的构造函数或重写、读取输入的分支和环境查询。仅靠参数默认值无法确定绘制时的最终值。

## 调用边界

| 类别 | 位置 | 构造 | 可传空值 | 对照内容 |
| --- | --- | --- | --- | --- |
| `required` | 10701 | 2479 | 1133 | 拒绝省略。仅在声明类型允许时测试显式空值。 |
| `local` | 3130 | 2647 | 117 | 使用本地常量。对照显式相同值及另一合法值。 |
| `super-default` | 499 | 499 | 15 | 跟踪提供常量的上级声明，再在调用处显式传入其他值。 |
| `super-null` | 1560 | 1560 | 1560 | 跟踪无表达式的父级形参，对照后续空值分支。 |
| `target-default` | 47 | 47 | 1 | 在类型代换后核查重定向目标及有效常量。 |
| `target-null` | 95 | 95 | 92 | 省略时接收方获得空值。显式传空值前复核公开类型。 |
| `implicit` | 8035 | 5641 | 8035 | 此处可选且无提供值的表达式。追踪正文如何处理空值。 |
| `no-body` | 127 | 0 | 98 | 抽象或外部方法无表达式。先识别实际实现再确定默认值。 |

`required` 与 `literalNull` 相互独立。严格的 [Dart 空值核查](https://dart.dev/null-safety/understanding-null-safety)与声明处子类型核查逐行一致。`yes` 的 11,051 个位置含 1,133 个必填输入。`no` 有 13,069 个。另两类结果在声明处同样拒绝空字面量。

- `generic` 有 73 个输入。代入实际类型实参并重查。可能为空的类型参数无法保证每种实例化都允许空值。
- `representation` 对应 [`BaselineOffset.minOf`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L1008) 即 `sdk29855.1`。[扩展类型](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985)封装 `double?`。用 `BaselineOffset.noBaseline` 测试无基线情形。空字面量不满足此签名。

## 追踪省略输入

`defaultSource` 指表达式提供位置。`defaultID` 关联[常量表](../evidence/flutter/3.50.4/default-values.tsv)。`value` 重列简写。对 206 个重定向输入，按命名标签或位置顺序并代换泛型，以 `redirect`、`targetType` 与 `targetNull` 标明接收方。其中 64 个必填。恰有 3 个输入的调用方与目标空值检查结果不同。

| 调用及键 | 判断及对照 |
| --- | --- |
| [`AlertDialog.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L508) · `sdk11277.23` | 省略 `insetPadding` 或传 `EdgeInsets`。仅[目标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L983)允许 `EdgeInsets?`。不能把省略改写成显式空值。 |
| [`SearchAnchor.bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L210) · `sdk25162.35` · `sdk25162.36` | 分别对照 `searchController` 与 `textCapitalization`。各自只有[目标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1259)接受空值。 |
| [`Key.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L44) · `sdk06509.1` | `ValueKey<String>` 将目标输入固定为 `String`。换成无约束类型参数会丢掉限制。 |
| [`CupertinoDialogRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L1475) · `sdk05116.3` | [继承的](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2597) `barrierDismissible` 为 `true`。对照显式 `false`。单独验证遮罩交互。 |
| [`TextField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L291) · `sdk26699.38` | `cursorWidth` 使用 `dv121` 即本地 `2.0`。先固定缩放和焦点，对照显式 `2.0`，再改变宽度。 |
| [`LongPressGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L283) · `sdk07381.2` | `postAcceptSlopTolerance` 有唯一显式空常量 `dv168`。即使省略结果与显式空值相同也保留来源表达式。 |
| [`DiagnosticsSerializationDelegate.copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3649) · `sdk06504.1` | 可选 `subtreeDepth` 拒绝空值。抽象签名无表达式。不能借用[构造函数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3655)的值。 |

## 解读常量

分析器从 3,145 个不同提供位置确定 3,676 个输入的常量值。各类型均可赋给接收声明。依赖断言及运行消费另行核验。按来源和常量摘要分为 476 条记录，分组仅适用于此版本。

- 合读 `id`、`kind`、`type` 及 `typeSource`。前缀 `v:` 表示显示数据。方括号内依次列位置值及 `key=value` 形式的命名值。字符串使用 JSON 引号。`construction` 概述部分命名引用的构成，省略对象内部。
- `reference` 给出已知直接符号。`origins` 保留含嵌套在内的引用符号。`dv019` 与 `dv310` 显示同色，仅前者记录嵌套常量。`dv325` 与 `dv344` 的私有缩放类型声明位置不同。
- 全部 706 个枚举默认值通过 `enumTarget` 关联[枚举项 ID](../evidence/flutter/3.50.4/variants.tsv)。140 个摘要指向 139 项。两个[命名默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L1278)分别指向常规路径遍历的 `parentScope` 与方向遍历的 `stop`。
- `uses` 统计位置，`sourceCount` 统计组内提供位置，`sample` 指出一个提供位置。按具体输入自身来源核查。后续回退、主题、交互与绘制结果在独立观测前均为 `unverified`。
