[English](../en/flutter-themes.md) | 简体中文 | [한국어](../ko/flutter-themes.md)

# Flutter 主题解析

[移动平台选择与主题覆盖](flutter-mobile-scope.md) · [自适应控件](flutter-adaptive.md)

[输入索引](flutter-theme-index.md) · [颜色角色及字体](flutter-palette.md) · [颜色名称](flutter-swatches.md) · [媒体](flutter-environment.md) · [对照案例](flutter-environment-scenarios.md)

采用[固定内置 SDK](flutter-declarations.md)，区分[独立包版本](flutter-packages.md)。从原调用方和该元素最近的继承数据追踪各项决定。主题可能同时改变布局、绘制、行为和无障碍。保留[控件审查](flutter-state.md)的部件状态解析。

## Material 应用选择

[`MaterialApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L998) 将空模式视为 `system`。先求模式及平台亮度，再求高对比度，按顺序取首个提供的主题。不会合成缺失的深色或高对比度主题。按实际主题亮度记录系统界面请求。请求本身无法验证系统画面。

| 模式 | 平台 | 高对比度 | 顺序 |
| --- | --- | --- | --- |
| `light` | `light` | `false` | `theme` → `ThemeData()` |
| `light` | `light` | `true` | `highContrastTheme` → `theme` → `ThemeData()` |
| `light` | `dark` | `false` | `theme` → `ThemeData()` |
| `light` | `dark` | `true` | `highContrastTheme` → `theme` → `ThemeData()` |
| `dark` | `light` | `false` | `darkTheme` → `theme` → `ThemeData()` |
| `dark` | `light` | `true` | `highContrastDarkTheme` → `darkTheme` → `highContrastTheme` → `theme` → `ThemeData()` |
| `dark` | `dark` | `false` | `darkTheme` → `theme` → `ThemeData()` |
| `dark` | `dark` | `true` | `highContrastDarkTheme` → `darkTheme` → `highContrastTheme` → `theme` → `ThemeData()` |
| `system` | `light` | `false` | `theme` → `ThemeData()` |
| `system` | `light` | `true` | `highContrastTheme` → `theme` → `ThemeData()` |
| `system` | `dark` | `false` | `darkTheme` → `theme` → `ThemeData()` |
| `system` | `dark` | `true` | `highContrastDarkTheme` → `darkTheme` → `highContrastTheme` → `theme` → `ThemeData()` |

共 12 行及四个可选主题的 16 种存在组合。完整静态决策表的 192 个选择如下。各分支包含提供了未使用主题的情况。显式空模式另作等价检查。

| `highContrastDarkTheme` | `darkTheme` | `highContrastTheme` | `theme` | `ThemeData()` |
| --- | --- | --- | --- | --- |
| 24 | 36 | 30 | 51 | 51 |

[选择与光标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L1020) 默认使用所选主色的 0.40 不透明度及主色本身。文本选择主题可覆盖。比较[嵌套选择范围](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L144)及实际输入组件。应用构建器接收主题之下的上下文。

## Material 工厂和叠层

[`ThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L265) 接受 90 个可选输入。区分未知调用表达式和空值，分开直接默认值与工厂内部赋值。以下按源码分区。

| 分区 | 输入 | 名称 |
| --- | --- | --- |
| 通用 | 13 | `adaptations`, `applyElevationOverlayColor`, `cupertinoOverrideTheme`, `extensions`, `inputDecorationTheme`, `materialTapTargetSize`, `pageTransitionsTheme`, `platform`, `scrollbarTheme`, `splashFactory`, `useMaterial3`, `useSystemColors`, `visualDensity` |
| 颜色 | 20 | `colorScheme`, `brightness`, `colorSchemeSeed`, `canvasColor`, `cardColor`, `disabledColor`, `dividerColor`, `focusColor`, `highlightColor`, `hintColor`, `hoverColor`, `primaryColor`, `primaryColorDark`, `primaryColorLight`, `primarySwatch`, `scaffoldBackgroundColor`, `secondaryHeaderColor`, `shadowColor`, `splashColor`, `unselectedWidgetColor` |
| 文本和图标 | 8 | `fontFamily`, `fontFamilyFallback`, `package`, `iconTheme`, `primaryIconTheme`, `primaryTextTheme`, `textTheme`, `typography` |
| 组件主题 | 46 | `actionIconTheme`, `appBarTheme`, `badgeTheme`, `bannerTheme`, `bottomAppBarTheme`, `bottomNavigationBarTheme`, `bottomSheetTheme`, `buttonTheme`, `cardTheme`, `carouselViewTheme`, `checkboxTheme`, `chipTheme`, `dataTableTheme`, `datePickerTheme`, `dialogTheme`, `dividerTheme`, `drawerTheme`, `dropdownMenuTheme`, `elevatedButtonTheme`, `expansionTileTheme`, `filledButtonTheme`, `floatingActionButtonTheme`, `iconButtonTheme`, `listTileTheme`, `menuBarTheme`, `menuButtonTheme`, `menuTheme`, `navigationBarTheme`, `navigationDrawerTheme`, `navigationRailTheme`, `outlinedButtonTheme`, `popupMenuTheme`, `progressIndicatorTheme`, `radioTheme`, `searchBarTheme`, `searchViewTheme`, `segmentedButtonTheme`, `sliderTheme`, `snackBarTheme`, `switchTheme`, `tabBarTheme`, `textButtonTheme`, `textSelectionTheme`, `timePickerTheme`, `toggleButtonsTheme`, `tooltipTheme` |
| 已弃用输入 | 3 | `buttonBarTheme`, `dialogBackgroundColor`, `indicatorColor` |

| 来源 | 解析与限制 |
| --- | --- |
| [`platform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L398) · [`visualDensity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3252) | 缺省使用默认目标平台。Android、iOS 和 Fuchsia 默认有填充的触控区域及标准密度，Linux、macOS 和 Windows 默认按内容收缩及紧凑密度。逐控件检查局部覆盖。 |
| [`VisualDensity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3188) · [`effectiveConstraints`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3330) | 每轴范围为 −4 至 4。标准、舒适及紧凑每轴分别为 0、−1、−2。[乘以 4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3307) 个逻辑像素得基础调整量，加入相应最小值后限制在零到最大值间。控件可能采用不同调整。 |
| [`useMaterial3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L413) · `splashFactory` | 默认真。未指定工厂时，Material 3 在原生 Android 使用闪光，其他目标使用波纹，关闭时使用飞溅。选定墨水工厂不能证明着色器支持。 |
| [`brightness`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L423) · `colorSchemeSeed` | 依次使用显式亮度、方案亮度和浅色。启用断言拒绝冲突。非空种子分别排斥显式方案、主色样及主色。关闭 Material 3 时种子仍进入生成分支。 |
| [`primaryColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L447) · [`fromSwatch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L476) | 种子或 Material 3 分支中，旧主色默认在深色用表面色、浅色用主色。画布、脚手架与卡片未指定时使用表面色。最终色样回退前追踪其余旧默认。保留三种颜色来源。 |
| [`applyElevationOverlayColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L458) · [`Material`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material.dart#L512) · [`applyOverlay`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/elevation_overlay.dart#L99) | 该默认在方案分支检查直接传入的亮度。比较显式深色和仅提供深色方案。此处 Material 3 绘制使用表面色调。旧叠层需正高度、启用标记、深色主题及忽略透明度后的表面色匹配。 |
| [`useSystemColors`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L687) · [`platformProvidesSystemColors`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1740) | 默认假。即使请求，固定原生引擎的能力值为假，[覆盖步骤](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1829) 会返回原主题。区分环境能力与意图。 |

## 继承、局部更改和适配

| 步骤 | 转换须保留 |
| --- | --- |
| [`Theme.of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L122) · [`InheritedTheme.capture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/inherited_theme.dart#L87) | 读取最近的 Material 范围，否则从 Cupertino 派生，再回退。应用本地化。路由捕获主题时保留路径中每个运行时类型最近的继承主题、目标边界和捕获时间。另查后续刷新。 |
| [`raw`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L700) · [`copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1484) | 区分完整主题、工厂调用及复制。复制缺少 `useSystemColors`、`colorSchemeSeed`、`primarySwatch`、`fontFamily`、`fontFamilyFallback` 和 `package`。[改变亮度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1641) 会复制配色。在假定默认重新计算前逐项比较此前解析的字段。 |
| [`extensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1819) · [`adaptationMap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L897) | 按声明的类型键关联并保留迭代顺序。测试同键项并反转顺序。用户自定义行为在独立观测前未解析。比较[扩展查询](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L993)及[适配查询](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L895)。 |
| [`Switch.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L593) · [`SwitchThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L930) | 独立观测尺寸和构建路径。各处都可能执行自定义适配。[默认适配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1897) 在 iOS 及 macOS 返回空开关主题，在其他平台保留传入主题。另用普通 Material 构造重复。 |
| [`AnimatedTheme`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L1056) · [`ThemeData.lerp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1938) | 动画样式能覆盖时长和曲线或禁用动画。普通默认值为 [200 ms](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L20) 和[线性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L249)。在曲线转换进度 0.5 前、当时和之后对比。平台、命中目标、墨水和 Material 代际离散切换。密度和[方案颜色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1281) 插值，方案亮度切换。 |
| [`ThemeExtension.lerp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1794) | 对各起始键，以结束端对应项或空值调用起始扩展。结束端独有键直接加入。测试共用键、移除及引入。区分应用定义插值及内置颜色插值。 |

## Cupertino 及混合范围

[`CupertinoApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L654) 解析自身主题或默认主题。系统界面亮度使用有效主题亮度并回退到平台。应用引入基础界面层级。选择区域为主色加 0.2 不透明度，光标为主色本身。[`CupertinoTheme.of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L69) 在当前上下文解析最近数据。主题未指定亮度时，[亮度查询](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L90) 可读取媒体亮度。

[默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L22) 覆盖全部 8 个[主题输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L181)。[`noDefault`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L275) 保留显式提供的值。更改祖先前对比未指定与显式设为旧有效默认值的情况。

| 输入 | 初始来源 |
| --- | --- |
| `brightness` | `null` |
| `primaryColor` | `CupertinoColors.systemBlue` |
| `primaryContrastingColor` | `CupertinoColors.white` |
| `textTheme` | `CupertinoColors.label, CupertinoColors.inactiveGray, primaryColor` |
| `barBackgroundColor` | `F0F9F9F9 / F01D1D1D` |
| `scaffoldBackgroundColor` | `CupertinoColors.systemBackground` |
| `selectionHandleColor` | `CupertinoColors.systemBlue` |
| `applyThemeToAll` | `false` |

- [Material 包装](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L156) 优先已有继承的 Cupertino 数据。否则先应用显式覆盖，[派生 Cupertino 数据](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L2970)。分开追踪亮度、方案的主色及其前景、脚手架背景和选择手柄。继承[图标主题](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L124) 是独立范围。
- [从 Cupertino 到 Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3072) 用 Cupertino 主色作种子，并向方案提供主色及对比色。此路径缺亮度时回退为浅色。以未指定主题亮度的深色媒体核查。
- [`CupertinoSwitch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L680) 优先显式激活轨道色。否则依次由组件标记、主题标记控制是否使用主色。回退到系统绿色。在消费端上下文解析所选[动态颜色](flutter-swatches.md)。

[dui 转换](flutter-model.md) 在转换有效值前保留所选环境、所属者、角色、局部覆盖、状态及动画采样。静态获取器无法证明帧捕获。未知扩展不得固定到调色板，未支持效果不得用任意色调代替。
