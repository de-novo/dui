[English](../en/flutter-widget-catalog.md) | 简体中文 | [한국어](../ko/flutter-widget-catalog.md)

# Flutter 组件目录与 SDK 范围

[按名称查找组件](flutter-widget-lookup.md) · [追踪输入](flutter-widget-counts.md) · [查询案例](flutter-widget-comparisons.md)

在[控件用例](flutter-scenarios.md)中查找 173 个具体组件所属类，其余 371 个见[其他组件用例](flutter-widget-scenarios.md)。两组互斥并覆盖 Flutter 3.50.4 导出的 544 个具体组件类。[官方索引](https://docs.flutter.dev/reference/widgets)列出其中 203 个。这是静态核对。应用可达性、渲染和平台验证另计。

## 类型去重

在 [143734198](https://github.com/de-novo/dui/tree/143734198f8cd3d5e072447303c321db342a2c2c) 沿用[固定审计](flutter-audit.md)、[导出判定](flutter-declarations.md)与[绑定归属](flutter-bindings.md)。所分析单元的 3,484 个类声明中有 931 个是 [`Widget`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart) 或其解析后祖先包含它。计入实现的接口，按解析后的声明标识合并重复导出。所选公共入口库从 931 个中导出 577 个，余下 343 个为私有，11 个有公开名称但在这些导出之外。后者包含条件分支与窗口 API。保留所选分支并区分同名声明。

保留 33 个抽象类以分析应用子类。下表按定义库和从左到右首个匹配基类划分具体类型。`ProxyWidget` 列排除之前两个子组。`RootWidget` 和 `ViewCollection` 属于其他路径。

| 库 | `StatefulWidget` | `StatelessWidget` | `RenderObjectWidget` | `InheritedWidget` | `ParentDataWidget` | `ProxyWidget` | 其他 | Σ | 绑定 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 117 | 51 | 100 | 18 | 6 | 3 | 2 | 297 | 11 |
| material | 74 | 64 | 0 | 51 | 0 | 0 | 0 | 189 | 116 |
| cupertino | 38 | 17 | 0 | 3 | 0 | 0 | 0 | 58 | 46 |
| Σ | 229 | 132 | 100 | 72 | 6 | 3 | 2 | 544 | 173 |

具体类型也未必可以公开构造或用于移动端。[`SelectableRegionSelectionStatusScope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3524) 只有私有构造函数。在其提供者下观察继承值。[`PlatformSelectableRegionContextMenu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart) 在 IO 分支构建时抛出异常。[`AppKitView` 和 `HtmlElementView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart) 面向其他平台。已弃用的 `ButtonBar`、`RawKeyboardListener` 和 `WillPopScope` 仍计入。逐一复查应用可达的调用点与私有包装。

[独立包](flutter-packages.md)从自身源码导出 Material 190 个、Cupertino 59 个具体组件类。多出的名称为 `MaterialUiCompatibilityBridge` 和 `CupertinoUiCompatibilityBridge`。查名或统计包装前记录所解析的包 URI。

## 核对目录卡片

[目录](https://docs.flutter.dev/ui/widgets)及 14 个分类页标注 Flutter 3.50 和 2026-12-09，字母索引标注 3.50 和 2026-05-05。2026-12-28 KST 审查时，索引有 114 个框架组件网址、1 个服务网址、53 个 `material_ui` 网址和 61 个 `cupertino_ui` 网址。按库、种类和成员将每个 API 与固定 SDK 及锁定包对照。`latest` 网址可能改变。两套解析在这些目标分类上一致。

| 页面 | 卡片 | URL ∪ | 具体类型 ∪ | 绑定 | 其他具体类型 |
| --- | --- | --- | --- | --- | --- |
| [index](https://docs.flutter.dev/reference/widgets) | 229 | 229 | 203 | 87 | 116 |
| [accessibility](https://docs.flutter.dev/ui/widgets/accessibility) | 3 | 3 | 3 | 0 | 3 |
| [animation](https://docs.flutter.dev/ui/widgets/animation) | 29 | 29 | 26 | 0 | 26 |
| [assets](https://docs.flutter.dev/ui/widgets/assets) | 4 | 4 | 3 | 0 | 3 |
| [async](https://docs.flutter.dev/ui/widgets/async) | 2 | 2 | 2 | 0 | 2 |
| [basics](https://docs.flutter.dev/ui/widgets/basics) | 11 | 11 | 11 | 6 | 5 |
| [cupertino](https://docs.flutter.dev/ui/widgets/cupertino) | 61 | 61 | 47 | 40 | 7 |
| [input](https://docs.flutter.dev/ui/widgets/input) | 4 | 4 | 4 | 1 | 3 |
| [interaction](https://docs.flutter.dev/ui/widgets/interaction) | 12 | 12 | 12 | 0 | 12 |
| [layout](https://docs.flutter.dev/ui/widgets/layout) | 46 | 46 | 44 | 4 | 40 |
| [material](https://docs.flutter.dev/ui/widgets/material) | 28 | 28 | 24 | 24 | 0 |
| [painting](https://docs.flutter.dev/ui/widgets/painting) | 10 | 10 | 10 | 0 | 10 |
| [scrolling](https://docs.flutter.dev/ui/widgets/scrolling) | 27 | 26 | 24 | 7 | 17 |
| [styling](https://docs.flutter.dev/ui/widgets/styling) | 3 | 3 | 3 | 0 | 3 |
| [text](https://docs.flutter.dev/ui/widgets/text) | 3 | 3 | 3 | 1 | 2 |
| 14 ∪ | 243 | 212 | 188 | 75 | 113 |

末行只合计 14 个分类。其 212 个网址均在索引内。其中 184 个出现一次，25 个两次，3 个三次。[滚动](https://docs.flutter.dev/ui/widgets/scrolling)单页重复 `CustomScrollView`。索引独有的 17 项是 15 个具体类、`ExpansionPanel` 与 `TabController`。

索引的 229 项中，除具体组件类外的 26 项分类如下。以链接目标为准。如 `CupertinoCheckBox` 指向 `CupertinoCheckbox`，通用按钮条目指向 `ButtonStyle`。

| 目标 | Σ | 标识 |
| --- | --- | --- |
| 抽象组件 | 2 | `AnimatedWidget`, `ImplicitlyAnimatedWidget` |
| 非组件类 | 21 | `AnimatedListState`, `AssetBundle`, `ButtonStyle`, `CupertinoColors`, `CupertinoDesktopTextSelectionControls`, `CupertinoDialogRoute`, `CupertinoDynamicColor`, `CupertinoLocalizations`, `CupertinoModalPopupRoute`, `CupertinoPage`, `CupertinoPageRoute`, `CupertinoScrollBehavior`, `CupertinoTabController`, `CupertinoTextSelectionControls`, `CupertinoTextThemeData`, `CupertinoThemeData`, `CupertinoThumbPainter`, `ExpansionPanel`, `SliverChildBuilderDelegate`, `SliverChildListDelegate`, `TabController` |
| 函数 | 2 | `showDatePicker`, `showTimePicker` |
| 具名构造函数 | 1 | `FloatingActionButton.extended` |

检查版本漂移时收集 `a.card.outlined-card`。将包含重复项和片段的 472 条 UTF-8 记录 `page + TAB + href + LF` 按字节排序。页面名沿用上表，含 `index`。SHA-256 为 `d95afee1707c46c2eaadae1855a14a811d2200da149cb93bb5b25532d6df158b`。复用统计前先比较变更目标。

## 查找缺失证据

采用索引的类链接和含 `SearchAnchor` 的[控件条目](flutter-bindings.md)所属类。统计这些类的显式公开构造函数。按声明标识连接每个[矩阵写法](flutter-declarations.md)的接收类型，含由此访问的继承成员。目标表示注册的模型路径，原因表示未转换写法，其他为组合或无写入条目。

| 索引 | 控件 | 类 | 构造函数 | 参数 | 有路径的类 | 路径 | 目标 | 原因 | 其他 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ✓ | ✓ | 87 | 131 | 2,288 | 80 | 706 | 589 | 89 | 28 |
| ✓ | – | 116 | 163 | 1,640 | 83 | 278 | 209 | 41 | 28 |
| – | ✓ | 86 | 108 | 1,683 | 62 | 516 | 444 | 56 | 16 |
| – | – | 255 | 287 | 1,857 | 138 | 461 | 300 | 87 | 74 |
| Σ |  | 544 | 689 | 7,468 | 363 | 1,961 | 1,542 | 273 | 146 |

控件集之外的 371 个类中，221 个有 739 条接收路径。其中 509 条有目标、128 条有原因、102 条为其他。对没有接收路径的 150 个，核对继承值、内容、结构、布局、无障碍与事件规则。两个清单都没有的 255 个中已有 138 个有路径。若每个未匹配名称都增设控件，会重复统计已有工作并混淆提供者与可见部位。

这 255 个中有 117 个在 3 项查找中均未命中。可在 [W01–W55](flutter-widget-scenarios.md) 找到没有任何上标的名称。先检查 W35 和 W36，其中全部 15 种类型在 3 项查找中都缺失。初始图像可能一致，但缺少按键处理或遍历规则会改变后续页面。
