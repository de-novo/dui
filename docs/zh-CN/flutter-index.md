[English](../en/flutter-index.md) | 简体中文 | [한국어](../ko/flutter-index.md)

# Flutter API 索引核对

[按所有者查询导出、读取、写入和继承方法](flutter-access-paths.md)

使用[声明快照](flutter-declarations.md)、[DUI 基线](https://github.com/de-novo/dui/tree/b5051446b8247014b84a1c2dc8966b543a77f2dd)和独立的 [API 索引](https://api.flutter.dev/flutter/index.json)。2026-12-28 (KST) 下载的索引有 92,965 条，SHA-256 为 `ce831bac47dbd3719dc3691ebdb4daa7b38ca2fe72f32193718a47a4f61b3c6b`。该资料会更新，确切构建版本未确认。用本地摘要识别变化，签名以固定 SDK 为准。

## 复现查询

1. 仅当 `qualifiedName` 首段完整匹配以下 14 个命名空间之一时纳入。保留库链接。此前按带点前缀排除时，5,080 个候选还包含一个范围外的库标题。修正后为 5,079 个。
2. 将各根映射到 SDK 库，通过分析器导出命名空间解析第一个标识。实例成员使用含继承成员的接口，分开查询读写。静态成员仅查指定归属。对[构造函数](https://dart.dev/language/constructors)去除重复类型名，再查 `new` 或命名构造函数。保留隐式与主构造函数。
3. 保留文档种类。运算符去掉 `operator ` 前缀，保留 `unary-` 和 `[]=`。否则 13 个一元取负可能与减法冲突。用声明归属、源码位置和参数个数消歧。公开接收者暴露成员时保留私有来源。
4. 属性优先读取声明，缺少时取写入声明。另保留写入目标。合成访问器关联字段，泛型成员关联基础声明。保留替换后的类型。

| 根 | 索引 | 非参数同名 | 仅参数同名 | 无同名 |
| --- | --- | --- | --- | --- |
| `animation` | 377 | 302 | 0 | 75 |
| `cupertino` | 2591 | 2388 | 0 | 203 |
| `dart:ui` | 1384 | 1047 | 8 | 329 |
| `foundation` | 589 | 492 | 2 | 95 |
| `gestures` | 892 | 720 | 0 | 172 |
| `material` | 14897 | 14172 | 2 | 723 |
| `painting` | 1329 | 1005 | 0 | 324 |
| `physics` | 70 | 56 | 0 | 14 |
| `rendering` | 3576 | 2316 | 26 | 1234 |
| `scheduler` | 116 | 89 | 0 | 27 |
| `semantics` | 475 | 424 | 0 | 51 |
| `services` | 2210 | 1971 | 0 | 239 |
| `widget_previews` | 46 | 39 | 0 | 7 |
| `widgets` | 7415 | 5775 | 54 | 1586 |
| Σ | 35967 | 30796 | 92 | 5079 |

保留 14 个库页面和 35,953 个符号。分析器能在这些命名空间中为每个符号找到归属。仅参数同名的 92 项全部通过非公开上层类型解析。索引省略多数继承路径，不能仅凭收录判断可用性。

## 5,079 项差异的去向

| 解析 | 行 |
| --- | --- |
| 归属名称重复的显式构造 | 2063 |
| 隐式构造 | 168 |
| 扩展类型主构造 | 1 |
| 按符号声明的本地运算符 | 332 |
| 继承公开 SDK 类型 | 1743 |
| 继承私有 SDK 类型 | 270 |
| `dart:core` | 261 |
| `listen` | 5 |
| 生成的枚举 `values` | 221 |
| 扩展类型表示字段 | 1 |
| 库标题 | 14 |

[BaselineOffset](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985) 两项为 `new` 与 `offset`。168 个隐式构造链接含 98 个具体类和 70 个抽象类。直接构造、继承与工厂仍需遵循[语言规则](https://dart.dev/language/class-modifiers)。

[工作区锁文件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L673)固定 `listen` 1.0.1。无同名的 5 条路径为 [SelectionRegistrant](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L260) 与 [PopNavigatorRouterDelegateMixin](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1606) 的 `addListener`、`removeListener`，加上 `SelectionRegistrant.value`。另一个读路径 `TextEditingController.value` 已匹配同名写入。其余外部读取来自 [dart:core](https://api.dart.dev/dart-core/Object-class.html)。

395 项运算符含本地 332 项、公开继承 4 项、私有继承 2 项和核心库 57 项。即使表达式折叠为常量，也保留输入和返回类型。

## 读写归属不同时


10,504 项属性中 10,500 项可读，878 项可读写，4 项只写。成对访问中 785 项本地，80 项同一继承归属，13 项归属分离如下。另有 11,875 项常量通过静态访问器读取。

| 接收者 | 读 | 写 |
| --- | --- | --- |
| `material.MaterialPointArcTween.begin` | `Tween.begin` | `MaterialPointArcTween.begin` |
| `material.MaterialPointArcTween.end` | `Tween.end` | `MaterialPointArcTween.end` |
| `material.MaterialRectArcTween.begin` | `Tween.begin` | `MaterialRectArcTween.begin` |
| `material.MaterialRectArcTween.end` | `Tween.end` | `MaterialRectArcTween.end` |
| `material.MaterialRectCenterArcTween.begin` | `Tween.begin` | `MaterialRectCenterArcTween.begin` |
| `material.MaterialRectCenterArcTween.end` | `Tween.end` | `MaterialRectCenterArcTween.end` |
| `rendering.RenderBackdropFilter.layer` | `RenderBackdropFilter.layer` | `RenderObject.layer` |
| `rendering.RenderFollowerLayer.layer` | `RenderFollowerLayer.layer` | `RenderObject.layer` |
| `rendering.RenderShaderMask.layer` | `RenderShaderMask.layer` | `RenderObject.layer` |
| `widgets.FocusScopeNode.descendantsAreFocusable` | `FocusScopeNode.descendantsAreFocusable` | `FocusNode.descendantsAreFocusable` |
| `widgets.RestorableEnum.value` | `RestorableValue.value` | `RestorableEnum.value` |
| `widgets.RestorableEnumN.value` | `RestorableValue.value` | `RestorableEnumN.value` |
| `widgets.TextEditingController.value` | `ValueNotifier.value` | `TextEditingController.value` |

只写

`rendering.PlatformViewRenderBox.hitTestBehavior`, `rendering.RenderTransform.transform`, `services.ServicesBinding.systemContextMenuClient`, `widgets.WidgetInspectorService.isSelectMode`

[TextEditingController](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L300) 在调试模式下转交前检查组字边界。分别测试选区、组字、通知及监听重入。[Tween](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L267) 端点可通过[子类写入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart#L154)更新。[RestorableEnum](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L615) 也专门处理写入。匹配同名写入不能证明当前值。

## 从 SDK 正向核查


此方向按源标识统计。47,664 条中留出 12,398 条参数记录用于[调用分析](flutter-values.md)。将索引符号映射到其余 35,266 个标识。成员页面保留两种访问器，库属性保留选中的顶层导出。同字段的访问器去重。合成、外部和继承名称不增加源标识。

| 条数 | 判定 |
| --- | --- |
| 33,732 | 至少一个索引链接。复用前核对成员标识和方向。 |
| 636 | 在所选导出之外。含移动范围外的 80 条。保留另外 556 条供追踪与可用性复查。 |
| 887 | 公开枚举值见下文归属页面对照。 |
| 2 | [CheckedState](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1084) 和 [Tristate](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1122) 的枚举构造。输入保留有限值集。 |
| 5 | [PositionedGestureDetails](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/gesture_details.dart#L19)、[DragGestureRecognizer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L81)、[BaseTapAndDragGestureRecognizer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L750)、[IOSSystemContextMenuItemData](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3162)、[IOSSystemContextMenuItem](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L244) 的构造。一种抽象接口与四个密封类。这些生成式构造无法直接实例化。 |
| 2 | [debugDefaultTargetPlatformOverride](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart#L106) 与 [timeDilation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L45) 的顶层读写同名。用包含写入后缀的导出键配对。 |
| 2 | [WidgetsBinding.windowingOwner](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1785) 的读和[写](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1811)均带 `@internal`。保留窗口条件并限制使用。 |

第二次统计对 2,268 个导出 SDK 类型各取一次，去除重复导入。判断适用性前，按归属、范围、访问种类和名称统计公开分析器项，共 72,631 个。依赖或核心库类型另有 788 个。条目可能抽象、受保护、合成或对应用不可用。

| 范围 | 分析器 | 索引关联 | 索引之外 |
| --- | --- | --- | --- |
| 构造 | 2505 | 2232 | 273 |
| 静态 | 13563 | 12676 | 887 |
| 本地实例 | 16518 | 16516 | 2 |
| 继承实例 | 40045 | 2464 | 37581 |
| Σ | 72631 | 33888 | 38743 |

索引外 273 个构造包括上述 7 个显式声明和 218 个枚举、48 个抽象类上的 266 个隐式项。索引外 37,581 个继承项包括 23,561 个方法、13,011 个读取和 1,009 个写入。实现或继承同一声明可产生比索引更多的访问路径。

## 枚举页面和适用条件

依次读取 221 个索引枚举类型所链接 API 页面中的值锚点。888 个名称含 887 个与源码顺序一致的公开值及一个私有标记。将限定名与 HTML 小写 SHA-256 组成的对按名称排序，编码为 UTF-8 紧凑 JSON 嵌套数组，不带结尾换行，再求摘要。采集摘要为 `9dc9845ff12f2676cf4dc88aa4aa3607a075cd76971fff5ac59a6d237c4a640f`。

[ContentSensitivity](https://api.flutter.dev/flutter/services/ContentSensitivity.html) 列出 `autoSensitive`、`sensitive`、`notSensitive` 和 `_unknown`。[声明](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L37)的末项为私有名称。保留其在 `values` 中的位置。调用平台前检查 [isSupported](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L134)。[读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L106)遇此标记抛出 `UnsupportedError`。通道空结果和越界索引分开测试。

910 个公开拼写的枚举值中，其余 23 个属于导出之外的 3 个类型。将 [AccessibilityEvaluationType](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L37)、[WindowDragEdge](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L282) 和 [WindowPositionerAnchor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_positioner.dart#L23) 保留为条件性来源证据。

## 接收者回归核查

将 [3,740 条接收路径](flutter-declarations.md)关联索引，再比较分析器目标位置。3,736 项同名同目标，包括 3,727 个实例读取、8 个静态读取和 1 个只写成员。其余 4 项为 `CircularProgressIndicator` 与 `LinearProgressIndicator` 的 `color` 和 `valueColor`。两者继承[同一对字段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L100)。应核实 4 条路径与 2 个源标识。逐状态核查实际优先值。查询不能证明应用执行、转换或像素结果。
