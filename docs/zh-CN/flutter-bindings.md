[English](../en/flutter-bindings.md) | 简体中文 | [한국어](../ko/flutter-bindings.md)

# Flutter 控件绑定与遗漏

[按名称查找组件](flutter-widget-lookup.md) · [追踪输入](flutter-widget-counts.md) · [查询案例](flutter-widget-comparisons.md)

将 [2f0e2f23c](https://github.com/de-novo/dui/tree/2f0e2f23ccaceaa63b939449b0e26f4a5f48961b) 的[绑定](../../rules/controls/bindings.v1.json)中 Flutter 条目与 Flutter 3.50.4 [声明](flutter-declarations.md)对照。按所有者和构造函数关联，无名构造函数使用类名。保留解析 URI 作为证据。这是名称查找审计。不能证明 CLI 已提取调用或正确绘制任何状态。

## 应观察的对象

类表的 186 个键中，179 个是类名，5 个是具名构造函数，2 个是搜索外观。179 个类中有 96 个有状态组件、75 个无状态组件，`ErrorWidget` 直接创建渲染对象。其余 7 个需追踪使用方。

| 名称 | 检查位置 |
|---|---|
| `CupertinoSheetRoute`, `ModalBottomSheetRoute` | 导航项、遮罩、路由结果和构建出的子树 |
| `NavigationRailDestination`, `Step` | 父级索引、活动部分、标签及选中图标或步骤状态 |
| `SearchDelegate` | 具体子类、查询、建议、结果和关闭返回值 |
| `BannerPainter`, `FlutterLogoDecoration` | 宿主几何、绘制命令与重绘依赖 |

[`SearchAnchor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L558) 是另一所有者。`SearchAnchor.docked` 和 `SearchAnchor.full-screen` 记录外观。`isFullScreen` 优先于主题平台。Android 与 iOS 默认全屏。构造函数键 `material.SearchAnchor.bar` 标识入口控件。与打开后的视图分开。

## 构造函数去重

[名称索引](../../crates/dui-native-map/src/content/names.rs)优先保留显式类条目。Flutter 表没有包前缀。53 条构造规则中，36 条无覆盖，17 条定制基础规则。`material.ExpansionPanelList.radio` 也出现在类表。因此共有 186 + 53 − 1 = 238 个不同的键。

从 238 个键去除 2 个外观和没有公开无名构造函数的类键 `widgets.SystemContextMenu`。其余 235 个对应 SDK 中 178 个无名和 57 个具名构造函数。180 个所有者共有 246 个显式公开构造函数及 4,029 个参数。下列 11 个构造函数的 208 个参数缺少精确键。生产端仍可经其他路径提供等效事实，计入前须取得证据。

| 用例 | 构造函数 | 参数 | 检查项 |
| --- | --- | --- | --- |
| C21 | [`cupertino.CupertinoActivityIndicator.partiallyRevealed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L50) | 4 | 对比部分显现 0、0.5、1 和旋转指示。 |
| C49 | [`cupertino.CupertinoSliverNavigationBar.search`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L1009) | 21 | 大标题折叠时追踪必需的搜索框。 |
| C72 | [`material.ActionChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_chip.dart#L134) | 26 | 同标签下对照静止与按下时的高度。 |
| C71 | [`material.Badge.count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/badge.dart#L67) | 13 | 在默认上限下测试 999 与 1,000，检查超出标签及隐藏状态。 |
| C72 | [`material.ChoiceChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/choice_chip.dart#L114) | 32 | 独立于按下和高度切换选中。 |
| C25 | [`material.Dialog.fullscreen`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L92) | 6 | 对照普通对话框的边距、形状、安全区及返回处理。 |
| C72 | [`material.FilterChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filter_chip.dart#L126) | 37 | 区分筛选变化、勾选标记和删除回调。 |
| C15 / C16 | [`material.SearchAnchor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L129) | 32 | 记录应用的两个构建器及上述视图选择规则。 |
| C61 | [`material.TabBar.secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L1067) | 32 | 用同一控制器对照主、次样式的默认值。 |
| C69 | [`widgets.ErrorWidget.withDetails`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5650) | 2 | 把异常与构建模式同绘制结果分开。 |
| C19 | [`widgets.SystemContextMenu.editableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L69) | 3 | 记录编辑状态、平台可用性与原生菜单可见性。 |

## 参数规则与派生事实

按照[控件参数优先级](../../crates/dui-native-map/src/content/bindings.rs)，先查精确绑定和具名覆盖，再查 38 个共享名称。匹配的 235 个构造函数每个参数位置只计一次。名称匹配不能证明值通过规则。

| 匹配 | 合计 | 样式目标 | 原因 | 组合或无写入 | 无样式路径 |
|---|---|---|---|---|---|
| 本地规则 | 82 | 12 | 35 | 0 | 35 |
| 共享规则 | 426 | 19 | 44 | 0 | 363 |
| 显式 null 规则 | 4 | 0 | 2 | 0 | 2 |
| 此表无匹配规则 | 3,309 | 1,414 | 122 | 64 | 1,709 |
| Σ | 3,821 | 1,445 | 203 | 64 | 2,109 |

4 条 null 规则包括中型与大型滑动栏的 `centerTitle` 和 `FlutterLogo` 的 `duration`、`curve`。其余 3,309 个参数中包含 `Text`、`SelectableText` 和 `ErrorWidget` 的 5 个位置参数。对既无名称规则也无接收路径的 1,709 项，先检查[内容](../../rules/input/content.v1.json)、动效、样式和运行事件证据再分类。

91 个类专用参数键中，8 个绑定的 19 个键在匹配构造函数上没有同名参数。归为遗漏前先查产生方。

| 用例 | 数量 | 所需证据 |
|---|---|---|
| C37 | 1 | `CupertinoDatePicker.dateTimeOrder` 来自[本地化文字](../../rules/input/content/flutter-words.v1.json)。与 `dateOrder` 分开。 |
| C43 | 1 | `CupertinoListSection.type` 取决于所选构造函数。 |
| C42 | 1 | 追踪 `CupertinoTextFormFieldRow.child` 内部的无边框编辑器。 |
| C09 | 1 | `Radio.checked` 需要实际分组与项目值的比较。 |
| C11 / C12 | 13 | 经 `sliderTheme` 追踪滑块 6 项和范围滑块 7 项。按部位检查轨道间距、形状、叠层和值指示器。 |
| C74 | 2 | `FlutterLogo` 和 `FlutterLogoDecoration` 的 `picture` 需要生成的标记。另查图像可用性。 |

## 外观与测量范围

186 个绑定中，83 个直接匹配 [Flutter](../../rules/controls/flutter.v1.json) 控件种类，53 个使用 [Material 3 基础](../../rules/controls/material3.v1.json)，50 个匹配 [Cupertino](../../rules/controls/cupertino.v1.json)。继承后检查各部位。种类查找不能验证槽和状态值。

[测量文件](../../rules/controls/measured/flutter.v1.json)中有 517 条 Material 3 和 81 条 Cupertino 记录。598 个用例涉及 39 种。绑定的 82 种中有 38 种与其相交，其余 44 种需要另查证据。仅测量中出现的 `time-input` 对应 `TimePickerDialog` 输入模式的 10 个用例。598 个状态列表中，407 个为空，191 个标明状态。空列表只表示该文件没有状态标注，无法证明默认、禁用或交互覆盖。

按[状态规则](flutter-state.md)和[转换用例](flutter-transitions.md)选择观察项和独立对照组。
