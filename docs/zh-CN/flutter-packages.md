[English](../en/flutter-packages.md) | 简体中文 | [한국어](../ko/flutter-packages.md)

# Flutter 包与区域设置差异

沿包切换依次检查[声明对](flutter-package-deltas.md)、[未变使用方](flutter-package-consumers.md)、[兼容传递](flutter-compatibility.md)、[对比与按钮表](flutter-expressive.md)、[影响路径](flutter-package-effects.md)与[验证场景](flutter-package-scenarios.md)。

[区域设置分析](flutter-locales.md)将此版本细分为[类矩阵](flutter-locale-index.md)与[消息表](flutter-messages.md)。

[Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) 仍导出已标记弃用的 [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/material.dart) 与 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/cupertino.dart)。[迁移指南](https://docs.flutter.dev/release/breaking-changes/material-ui-and-cupertino-ui)说明了独立包。即使类名相同，也先核对应用实际解析的导入 URI 和锁文件。审计时不改导入。

## 对照范围

在 [2e6e69418](https://github.com/de-novo/dui/tree/2e6e694183bd9b9bc498be16b2e15d58935caf7d) 按[声明对照方法](flutter-declarations.md)以 SDK 工作区锁文件为例。应用锁文件不同时需重新比较。读取库前核对压缩包 SHA-256。

| 输入 | Dart 文件 | 压缩包摘要或 SDK 修订版 |
|---|---|---|
| [material_ui 1.5.0](https://pub.dev/packages/material_ui/versions/1.5.0) | 227 | `32d98f11cf5942a095a8c3e01b03e4de3b17941437713dcf36b1088fb62e23d2` |
| [cupertino_ui 1.1.1](https://pub.dev/packages/cupertino_ui/versions/1.1.1) | 56 | `c23816577a1280cff409e989541767887011f8f1d8c1863a794ed308af46f2a9` |
| [flutter_localizations](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib) | 9 | `fd84ba6db81a704a5cc59ea539c3ecc244c930b3` |

新增 292 个单元产生 0 个分析器错误、0 个警告及 1,071 条信息诊断。按名称与解析来源统计导出，再按种类和所有者比较公开声明。参数按具名标签或位置、显示类型、可空性、必需性、本地及转发默认表达式、弃用标记对照。相同的显示类型仍可能指向不同库。

| SDK → 包 | Material | Cupertino |
|---|---|---|
| 导出名称 | 1,894 → 2,023 | 1,491 → 1,613 |
| 相同源码目标 | 1,370 | 1,370 |
| 名称相同、来源不同 | 524 | 121 |
| 新增 / 移除导出名称 | 129 / 0 | 122 / 0 |
| 本库公开声明 | 14,803 → 29,878 | 2,529 → 7,869 |
| 构造函数 | 423 → 544 | 101 → 221 |
| 构造参数 | 5,205 → 6,421 | 1,014 → 2,211 |
| 已有构造函数新增参数 | 13 | 4 |
| 新增本地化构造参数 | 1,200 | 1,190 |
| 迁移桥接新增参数 | 3 | 3 |
| 所有者拼写和显示类型不变的矩阵接收名称 | 2,073 / 2,073 | 253 / 253 |

已有的 6,219 个构造参数通过上述对照。跨包共享的框架导出仅计一次。来源标识改变的 645 个单独保留。匹配无法证明赋值兼容性、新 URI 的转换器登记、样式解析或行为一致。

## 应用中需核对的变化

下列是已有构造函数新增的 17 个可选具名参数。没有本地默认表达式表示隐式 null。先核对固定压缩包内的 `lib/src`，再使用[场景 ID](flutter-scenarios.md)。

| 所有者 | 新增参数名 | 检查 |
| --- | --- | --- |
| C02 · `ButtonStyle` | `sizeVariant`, `shapeVariant`, `iconButtonWidth` | `xSmall / small / medium / large / xLarge` × `round / square` × `narrow / standard / wide`。先查按钮样式再查主题，测量绘制与命中区域。 |
| C02 · `IconButtonThemeData` | `variant` | 在 Material 3 分支省略时取 `material3`。将上述 30 种组合与 `material3Expressive` 对照。 |
| C47 · `DataTable`, `DataTableThemeData`, `PaginatedDataTable` | `sortIconBuilder` | 只有可排序列用排序及升序标记调用构建器。顺序为表、主题、内置箭头。记录返回的组件。 |
| C13 · `InputDecoration` | `labelTextDirection` | 独立于编辑方向比较标签的环境方向、`ltr` 和 `rtl`。`collapsed` 固定该字段为 null。 |
| C04 · `MaterialPage`, `MaterialPageRoute`, `CupertinoPage`, `CupertinoPageRoute` | `includeRouteSemantics` | 默认 true。切换路由范围和显式子节点。分别记录焦点、返回和播报。 |
| C29 · `MenuAnchor` | `semanticLabel` | 在打开的子菜单上比较省略与指定标签，关闭时检查是否排除。 |
| C02 · `ThemeData` | `contrastLevel` | 默认 0.0。无种子时调试检查允许 0.0、0.5 和 1.0。有种子时按 SDK 误差检查 −1.0…1.0。两条分支都测 0.25。 |
| C68 · `TooltipThemeData` | `ignorePointer` | 依次看组件、主题、是否存在普通消息。对照富文本消息、悬停、触摸与关闭。 |
| C27 · `CupertinoSheetRoute`, `CupertinoSheetTransition` | `hasPlatformViews` | 默认 false。true 改变变换滤波。分别检查进入的面板和下层面板。标记无法证明原生同步。 |

相同名称也出现在 `ButtonStyle.copyWith` 和 `IconButton.styleFrom` 中，各 3 个，另在 `DataTableThemeData.copyWith`、`InputDecoration.copyWith` 和 `TooltipThemeData.copyWith` 中各 1 个。Cupertino 面板标记也出现在 `showCupertinoSheet` 与 `CupertinoSheetTransition.delegateTransition`。C37 检查新增的 `CalendarDelegate.keyboardInputFormatters` 方法，基础返回值为 null。

## 同名声明的差异

对匹配的本库公开声明排除类型容器，使用分析器对照注释与元数据后首个词元至结束词元。Material 的 14,367 项中有 46 项差异（13 个构造函数、28 个方法、5 个读取访问器）。Cupertino 的 2,435 项中有 10 项差异（7 个构造函数、2 个方法、1 个函数）。包含签名比较。即使词元相同，私有函数、依赖及平台分支也可能改变行为。

- C59 · [`CupertinoTabBar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/bottom_tab_bar.dart) 在 SDK 调试断言中要求至少 2 项。独立包允许 1 项。检查 0、1、2 项，负索引和等于长度的索引。
- C13 · `TextField`、`CupertinoTextField` 和 `CupertinoTextField.borderless` 对换行与键盘类型的检查从对象同一性变为相等性。改变单行、多行和键盘动作。运行结果差异未确认。加上标签栏与对比度变化，共计全部 5 处构造断言集差异。
- C14、C31、C51 · 追踪包内 `Autocomplete`、`PopupMenuButton` 和 `DrawerHeader`。记录高亮候选项的选中语义、含子组件菜单按钮的启用与展开状态及标题语义。即使绘制相同也检查语义树。

## 区域选择与回退

把[生成的语言集合与资源](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n)与各包的 `lib/src/l10n` 对照。逐个同名 ARB 文件比较顶级键的并集，排除以 `@` 开头的元数据。Material 和 Cupertino 均无缺键或值差异。占位符元数据、应用翻译、字体、复数格式和屏幕输出仍需核对。

| 库 | 语言代码 | 区域类 | SDK ARB | 相等消息对 |
|---|---|---|---|---|
| Widgets | 82 | 120 | 117 | — |
| Material | 82 | 119 | 116 | 17,206 |
| Cupertino | 81 | 118 | 115 | 4,404 |

[解析区域](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart)时先调用列表回调，再调用单区域回调，两者均无值才用[基本匹配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart)。保留顺序、文字系统和国家。无偏好时选支持列表首项。每个运行时类型载入首个支持该区域的委托。分记解析区域、类型、方向、消息、格式化值、文字缩放和字体。应用配置见[国际化指南](https://docs.flutter.dev/ui/internationalization)。

| 用例 | 建议条件与判断依据 |
|---|---|
| L01 · C37 | `ko-KR` → `en-US`。更改支持顺序，将应用委托放在全局委托之前。检查日期标签、格式与验证消息的来源。 <a id="case-l01"></a> |
| L02 · C13 | 首选 `zh-Hant-TW`，提供 `zh-Hans` 与 `zh-Hant`。先检查文字系统匹配，再检查仅按语言回退。显式指定输入框方向后复测。 <a id="case-l02"></a> |
| L03 · C29 | 对比 `ar` 与 `ps`。Widgets 和 Material 均含两者，Cupertino 缺少 `ps`。无匹配委托时记录资源缺失和查询失败情况，不虚构英文标签。 <a id="case-l03"></a> |
| L04 · C04 | 对比独立包父组件与旧版子组件使用 `MaterialUiCompatibilityBridge` 或 `CupertinoUiCompatibilityBridge` 前后。核对两边主题查询和委托类型。两个桥接组件均已弃用，只映射部分主题字段。 <a id="case-l04"></a> |
| L05 · C19 | [Widgets 注释](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/widgets_localizations.dart)列出 `sd`，生成集合未包含。分别检查生成的 RTL 项 `ar / fa / he / ps / ur` 与应用显式提供的 `sd` 委托。 <a id="case-l05"></a> |

以上为源码对照及建议观察项。未进行迁移、宿主运行、语音输出或渲染测试。
