[English](../en/flutter-handoff-limits.md) | 简体中文 | [한국어](../ko/flutter-handoff-limits.md)

# Flutter 未匹配决策的输入

[逐项查阅未匹配位置的接收者与外部实现](flutter-implementation-unread.md)。

[值路径](flutter-handoffs.md) · [匹配规则](flutter-handoff-fields.md) · [缺失关联](flutter-handoff-limits.md) · [其他操作数](flutter-handoff-operands.md) · [变更追踪](flutter-handoff-cases.md) · [原计数](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

`24,194` 个位置中有 `5,802` 个的 `grade` 为 `none`。先按 `input` 关联[公开形参](flutter-input-paths.md)，检查其他列后再判断。对连 `usePath` 都没有的 `2,176` 个位置先查接口或外部所有者。它们包括 `2,031` 个方法形参、`129` 个构造形参、`10` 个设置器形参和 `6` 个函数形参。

| `use` | 全部未匹配 | 组件集合 | 下一步 |
| --- | --- | --- | --- |
| `use` | 2,931 | 377 | 组件位置中 `81` 个为 `localCall`，`6` 个为 `call`，另有 `290` 个其他使用。区分注册、调用及返回。 |
| `aux` | 496 | 0 | 辅助代码可能只比较对象。 |
| `guard` | 188 | 12 | 两个应用构造入口的 [Material 网格](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L1150)，以及两个组件应用构造入口的[检查器、三个相关构建器和横幅](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1756)。保留断言模式。 |
| `other` | 11 | 0 | 纳入移动分析前先核对单元范围。 |
| `none` | 2,176 | 28 | 复查下方的契约、忽略输入、桩及同名值。 |

## 无使用路径的全部 28 个组件位置

结合[字段复核](flutter-field-review.md)查阅。按构造位置计数，默认与路由入口可分别计入。SDK 外部仍可读取公开字段。未观测效果保留为 `unverified`。

| 输入 | 位置 | 依据与区分方法 |
| --- | --- | --- |
| [`useInheritedMediaQuery`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L369) | 6 | `CupertinoApp`、`MaterialApp` 和 `WidgetsApp` 的两个入口。SDK 标为忽略。单独改变外围视图。 |
| [`YearPicker.initialDate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) | 1 | 已忽略。固定 `selectedDate` 后再单独改变它。 |
| [`LayoutBuilder.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L232), `SliverLayoutBuilder.builder` | 2 | 读取抽象构建器契约。分别验证实际接收者、约束及构建器调用。 |
| [`PreferredSize.preferredSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L3048) | 1 | 检查应用栏选择的实现及含顶部内边距的高度。 |
| [`PlatformSelectableRegionContextMenu.child`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L31) | 1 | I/O 桩接收子项。验证平台选择与使用时的失败。 |
| [`checkerboardRasterCacheImages`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L180), [`checkerboardOffscreenLayers`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L258) | 8 | 两种样式应用各两个构造入口，每个入口两个位置。独立检查引擎诊断。 |
| [`NavigationRailDestination.indicatorColor` 与 `indicatorShape`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1110) | 2 | [导航栏](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L484)读取自身值、主题和默认值，再[按条件传入两项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L526)。为每个来源设不同值，仅改变目标项。 |
| [`CupertinoCheckbox.inactiveColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/checkbox.dart#L110) | 1 | 已弃用。[解析后的填充](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/checkbox.dart#L419)进入绘制器的同名字段。分别变更按状态解析的填充。 |
| [`CupertinoTextField.onTapUpOutside`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L279) | 2 | 含[无边框入口](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L419)。分别记录外部按下与抬起。 |
| [`FormField.errorBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L525) | 1 | 在相同校验错误下比较基础表单字段与[捕获自身参数的子类](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L223)。 |
| [`GestureDetector.onTapMove`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L244) | 1 | 区分点按移动、取消和拖动回调。 |
| [`RawScrollbar.pressDuration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1023) | 1 | 比较零与正延迟，记录实际触发的识别器。 |
| [`Stepper.margin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L222) | 1 | 存在[测试引用](flutter-field-review.md)。固定 [`stepIconMargin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L792) 比较内容矩形。 |

## 核对先前匹配的 30 个位置

此前移动匹配 `4,304` 个中，`4,240` 个在 `symbol` 或更窄范围内仍匹配，`7` 个需计算，`27` 个需辅助代码，`30` 个无本次目标。首次调查允许输入存储子树内的字段或断言中的引用。保留这些关联供复核。

| 原检查 | 位置 | 缺失步骤 |
| --- | --- | --- |
| [`cb46802`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L99) · [`cb46807`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L143) | 2 | 两个构造入口的 `InteractiveViewer.boundaryMargin`。直接检查在断言内。 |
| [`cb08797`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L1150) · [`cb41898`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1758) · [`cb41902`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1771) | 6 | 开启断言时的网格、检查器与横幅。 |
| [`cb02104`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/adaptive_text_selection_toolbar.dart#L212) · [`cb08692`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart#L300) · [`cb53854`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L219) | 4 | 工具栏与系统菜单接收状态对象。解析提取的菜单项。 |
| [`cb10708`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L303) · [`cb10709`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L305) · [`cb15877`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_date_picker_form_field.dart#L74) · [`cb15892`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_date_picker_form_field.dart#L220) | 5 | 两对日期边界和日历委托。追踪 `dateOnly` 结果。 |
| [`cb42263`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5079) · [`cb46612`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1220) | 3 | 提取 `Positioned` 和 `AnimatedPositioned` 的矩形分量。 |
| [`cb46461`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L1209) | 1 | `Image.network` 的提供者封装 `webHtmlElementStrategy`。另查生成的图像身份。 |
| [`cb47127`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L675) · [`cb50093`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L620) | 2 | `Localizations.override` 从上下文取区域设置。`Router.withConfig` 从配置选择提供者。 |
| [`cb53216`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L921) | 7 | 条片构建器进入委托。预计子项数另行计算。 |
