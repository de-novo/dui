[English](../en/flutter-migration.md) | 简体中文 | [한국어](../ko/flutter-migration.md)

# Flutter 转换路径与产品可达范围

[#2033](https://github.com/de-novo/dui/issues/2033)、[#2038](https://github.com/de-novo/dui/issues/2038) 的[核对版本](https://github.com/de-novo/dui/tree/63b769c91f46447a412049166a4da6426f56e856)。CLI 有 Flutter 路由发现路径，原生样式转换器另有验证工具路径。发现报告和工具桥接都没有将运行中的 Flutter 界面提供给交付渲染器。本次静态核查源码和清单。


## CLI 与验证工具


- [映射分派](../../crates/dui/src/screen_map.rs)无显式目标时可选择[原生路由发现](../../crates/dui/src/native_map.rs)。先核实配置排除条件和应用根目录。同目录存在 `pubspec.yaml` 和匹配的原生 JavaScript 包时，后者可优先。[Dart 工具](../../adapters/native-map/flutter/bin/discover.dart)要求依赖 Flutter SDK，扫描 `lib` 下 Dart 文件。
- [发现清单](../../adapters/native-map/flutter/pubspec.yaml)锁定 analyzer 14.7.0。[SDK 核查](flutter-declarations.md)使用 14.8.0。分别记录可执行文件、工具锁和包配置。CLI 对 Dart 版本输出及内嵌文件求哈希，先离线恢复锁定依赖，失败后可联网重试。空缓存需要另行准备。本次未运行任何恢复。
- 归档保存声明界面、已解析与未解析关系、局限及另行声明的源码预览。此路径 `report.json` 的 `cells` 为空。界面声明不提供运行状态、生效装饰、命中结果或像素证据。
- 核查各[工作区成员](../../Cargo.toml)，从 [dui](../../crates/dui/Cargo.toml) 递归查普通与构建本地依赖，含可选和目标专用条目，排除开发依赖。此宽范围仍只到达 17 个成员中的 14 个，缺少 [dui-native-map](../../crates/dui-native-map/Cargo.toml)。未检查二进制或动态执行。
- 验证工具的[离线转换](../../scripts/platforms/convert.mjs)关联输入顺序、上下文和来源。[样式处理](../../adapters/native-map/style-facts.mjs)和[对象传递](../../adapters/native-map/inputs.mts)使用 [WASM 桥接](../../adapters/native-map/rust.mts)及[示例入口](../../crates/dui-native-map/examples/native-map-tools.rs)。按 [Rust 选择与写入](../../crates/dui-native-map/src/inputs/declarations/write.rs)追踪具体路径。无单位、未知单位、缺值、显式空值、不透明回调和未解析结果有不同表示。

## 上下文操作


在[周边条件](../../rules/input/native-surroundings.v1.json)内，以表和操作标识分派判定，以操作和完整输入路径标识绑定，以文件和函数标识实现。单独保存选项、启用条件、默认值、输出和失败。迁移 Rust 时对相同固定用例比较原路径和替换路径。另行要求产品接入及独立对照。这些判定独立于 [57 个样式读取器](flutter-conversion.md)。

388 条规则为 427 条不同输入路径选择 74 个操作。其中 205 条已关联，216 条在直接转换外有判定，3 条已注册无写入，3 条在样式表之外。`safeArea` 与 Compose 共用，`barBackground` 与 Android 共用。每个操作保留一个判定及各平台选项。

末 3 个为 [CarouselController.initialItem 和 leadingItem](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1900)、[FlexibleSpaceBarSettings.isScrolledUnder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/flexible_space_bar.dart#L419)。分别记录初始位置、连接后滚动读取和继承滚动状态。见[回读实例](flutter-traces.md)。

## Rust 入口


[Flutter 分派表](../../crates/dui-native-map/src/flutter/mod.rs)经[桥接](../../adapters/native-map/flutter.mts)提供覆盖 265 条路径的 40 个操作。共有 38 个不同函数。`limitWhenOpen` 与 `sizeWhenOpen` 共用函数，`flutterOpenType` 和 `flutterTextStyle` 也共用。各自参数判定仍要核实。

| 操作 | 入口 | 标识 | 关联 | 另行判定 | 首个写法 |
| --- | --- | --- | --- | --- | --- |
| `actionLine` | [`placement::action_line`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L236) | 2 | 0 | 2 | `material.SnackBar.actionOverflowThreshold` |
| `barRoom` | [`buttons::room`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L98) | 2 | 0 | 2 | `material.ButtonBar.layoutBehavior` |
| `behindBar` | [`placement::behind`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L216) | 2 | 0 | 2 | `material.Scaffold.extendBody` |
| `borderLayer` | [`defaults::border`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L222) | 2 | 0 | 2 | `material.Material.borderOnForeground` |
| `buttonText` | [`buttons::text_color`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L71) | 6 | 0 | 6 | `material.MaterialButton.textTheme` |
| `cellOrder` | [`defaults::cell`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L261) | 2 | 0 | 2 | `widgets.TwoDimensionalScrollView.mainAxis` |
| `chipCheck` | [`buttons::chip`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L179) | 1 | 0 | 1 | `material.ChipThemeData.brightness` |
| `cursorNotifier` | [`editing::notifier`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/editing.rs#L71) | 1 | 1 | 0 | `rendering.RenderEditable.showCursor` |
| `denser` | [`defaults::density`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L134) | 3 | 0 | 3 | `material.RawMaterialButton.visualDensity` |
| `displayCorners` | [`defaults::corners`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L279) | 1 | 0 | 1 | `dart:ui.FlutterView.displayCornerRadii` |
| `edgesInside` | [`placement::edges`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L71) | 1 | 0 | 1 | `widgets.RelativePositionedTransition.size` |
| `filterLayer` | [`defaults::filter`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L186) | 3 | 0 | 3 | `widgets.BackdropFilter.blendMode` |
| `flutterOpenType` | [`text_style::settings`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/text_style.rs#L235) | 2 | 2 | 0 | `painting.TextStyle.fontFeatures` |
| `flutterTextStyle` | [`text_style::settings`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/text_style.rs#L235) | 166 | 166 | 0 | `painting.TextStyle.decoration` |
| `freeChild` | [`buttons::free`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L279) | 1 | 0 | 1 | `widgets.InteractiveViewer.constrained` |
| `heightShadow` | [`buttons::shadow`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L145) | 1 | 0 | 1 | `material.DropdownButton.elevation` |
| `iconColors` | [`defaults::icon`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L253) | 1 | 0 | 1 | `widgets.ImageIcon.useOriginalColors` |
| `leftCursor` | [`defaults::cursor`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L246) | 2 | 0 | 2 | `widgets.EditableText.backgroundCursorColor` |
| `limitWhenOpen` | [`placement::constrained`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L31) | 4 | 0 | 4 | `rendering.RenderLimitedBox.maxWidth` |
| `lineColor` | [`buttons::line`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L195) | 1 | 0 | 1 | `material.TabBar.automaticIndicatorColorAdjustment` |
| `magnifierPlace` | [`defaults::magnifier`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L65) | 1 | 0 | 1 | `cupertino.CupertinoTextMagnifier.horizontalScreenEdgePadding` |
| `menuAligned` | [`buttons::menu`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L134) | 3 | 0 | 3 | `material.ButtonThemeData.alignedDropdown` |
| `middleAt` | [`defaults::middle`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L85) | 2 | 0 | 2 | `cupertino.CupertinoMenuItem.leadingMidpointAlignment` |
| `middleOfBar` | [`placement::middle`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L182) | 5 | 0 | 5 | `material.AppBar.centerTitle` |
| `movedEdge` | [`placement::moved`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L112) | 1 | 0 | 1 | `material.RefreshIndicator.edgeOffset` |
| `ownRoom` | [`placement::room`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L61) | 2 | 0 | 2 | `rendering.RenderConstrainedOverflowBox.fit` |
| `placeInParent` | [`placement::offset`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L174) | 1 | 0 | 1 | `rendering.BoxParentData.offset` |
| `raisedBar` | [`buttons::bar`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L252) | 2 | 0 | 1 | `material.SliverAppBar.forceElevated` |
| `raisedSurface` | [`buttons::surface`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L213) | 1 | 0 | 1 | `material.ThemeData.applyElevationOverlayColor` |
| `scrollbarOrientation` | [`wheel::orientation`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/wheel.rs#L80) | 2 | 2 | 0 | `material.Scrollbar.scrollbarOrientation` |
| `selectionControls` | [`editing::controls`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/editing.rs#L60) | 1 | 0 | 0 | `widgets.EditableText.selectionControls` |
| `shareOfChild` | [`placement::share`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L129) | 4 | 0 | 4 | `widgets.SizeTransition.sizeFactor` |
| `sizeWhenOpen` | [`placement::constrained`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L31) | 2 | 0 | 2 | `widgets.Placeholder.fallbackWidth` |
| `strutFont` | [`defaults::font`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L290) | 9 | 9 | 0 | `widgets.Text.strutStyle` |
| `tabMark` | [`placement::mark`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L224) | 3 | 0 | 3 | `material.TabBar.indicatorSize` |
| `tooltipPlace` | [`defaults::tooltip`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L30) | 5 | 0 | 5 | `widgets.TooltipPositionContext.target` |
| `treeStep` | [`placement::tree_step`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L94) | 2 | 0 | 2 | `rendering.RenderTreeSliver.indentation` |
| `typography` | [`typography::styles`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/typography.rs#L51) | 1 | 0 | 1 | `material.ThemeData.typography` |
| `wheelBounds` | [`wheel::bounds`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/wheel.rs#L5) | 10 | 10 | 0 | `widgets.ListWheelScrollView.itemExtent` |
| `wheelLens` | [`wheel::lens`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/wheel.rs#L38) | 4 | 4 | 0 | `widgets.ListWheelScrollView.magnification` |

## 验证脚本入口


其余 162 条路径的 34 个操作从[脚本处理](../../adapters/native-map/surroundings.mts)开始。继续追踪委托调用，包括[绘制](../../adapters/native-map/drawing.mts)中的 `notchedBar` 及[控件解析](../../adapters/native-map/control-resolution.mjs)中的方向规划。脚本入口不能说明整个操作均待迁移。

| 操作 | 入口 | 标识 | 关联 | 另行判定 | 首个写法 |
| --- | --- | --- | --- | --- | --- |
| `barBackground` | [`android-windows.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/android-windows.mjs#L22) | 4 | 0 | 4 | `services.SystemUiOverlayStyle.systemNavigationBarContrastEnforced` |
| `boxInLine` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L51) | 2 | 2 | 0 | `painting.PlaceholderSpan.alignment` |
| `callback` | [`callback-results.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/callback-results.mjs#L15) | 27 | 2 | 25 | `rendering.RenderClipOval.clipper` |
| `callbackPlace` | [`callback-results.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/callback-results.mjs#L30) | 2 | 0 | 2 | `material.Tooltip.positionDelegate` |
| `carouselItems` | [`carousel-items.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/carousel-items.mjs#L7) | 5 | 0 | 3 | `material.CarouselView.flexWeights` |
| `clipMode` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L7) | 14 | 1 | 13 | `rendering.ClipRRectLayer.clipBehavior` |
| `clippedOverlap` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L89) | 4 | 0 | 4 | `rendering.RenderSliverClipRRect.clipOverlap` |
| `collapsingBackground` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L102) | 1 | 0 | 1 | `material.FlexibleSpaceBar.collapseMode` |
| `columnsByWidth` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L131) | 1 | 0 | 1 | `rendering.SliverGridDelegateWithMaxCrossAxisExtent.maxCrossAxisExtent` |
| `crossOrder` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L138) | 5 | 0 | 5 | `rendering.RenderViewportBase.crossAxisDirection` |
| `decodedSize` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L40) | 4 | 0 | 4 | `painting.ResizeImage.width` |
| `eachRow` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L71) | 1 | 0 | 1 | `rendering.RenderTable.rowDecorations` |
| `fillRemaining` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L72) | 1 | 0 | 1 | `widgets.SliverFillRemaining.hasScrollBody` |
| `imageCenter` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L29) | 4 | 1 | 3 | `painting.DecorationImage.centerSlice` |
| `keyboard` | [`screen-insets.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/screen-insets.mjs#L34) | 3 | 0 | 3 | `cupertino.CupertinoPageScaffold.resizeToAvoidBottomInset` |
| `lineOfFont` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L61) | 1 | 1 | 0 | `painting.TextStyle.decorationThickness` |
| `middleTitle` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L117) | 1 | 0 | 1 | `cupertino.CupertinoSliverNavigationBar.alwaysShowMiddle` |
| `notchedBar` | [`drawing.mts`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/drawing.mts#L127) | 3 | 0 | 3 | `material.BottomAppBar.shape` |
| `ownColumns` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L41) | 2 | 0 | 2 | `rendering.RenderTable.textDirection` |
| `ownOffset` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L58) | 1 | 0 | 1 | `widgets.SlideTransition.textDirection` |
| `ownOrder` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L29) | 5 | 0 | 5 | `rendering.RenderFlex.textDirection` |
| `ownPicture` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L48) | 4 | 0 | 4 | `widgets.Icon.textDirection` |
| `ownSides` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L24) | 14 | 0 | 14 | `rendering.RenderAligningShiftedBox.textDirection` |
| `pageEnds` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L62) | 2 | 0 | 2 | `widgets.PageView.padEnds` |
| `restingBackground` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L110) | 2 | 0 | 2 | `cupertino.CupertinoNavigationBar.automaticBackgroundVisibility` |
| `safeArea` | [`screen-insets.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/screen-insets.mjs#L16) | 16 | 0 | 16 | `widgets.SafeArea.left` |
| `scrollbarSide` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L63) | 1 | 0 | 1 | `widgets.ScrollbarPainter.textDirection` |
| `selectionToolbar` | [`toolbar-places.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/toolbar-places.mjs#L18) | 14 | 0 | 14 | `cupertino.CupertinoAdaptiveTextSelectionToolbar.anchors` |
| `shrinkingHeader` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L79) | 2 | 0 | 2 | `rendering.RenderSliverPersistentHeader.minExtent` |
| `shrinkingRow` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L124) | 1 | 0 | 1 | `cupertino.CupertinoSliverNavigationBar.bottomMode` |
| `sliverStack` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L142) | 4 | 4 | 0 | `rendering.RenderViewportBase.paintOrder` |
| `textScale` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L16) | 2 | 0 | 0 | `widgets.Icon.applyTextScaling` |
| `viewLimits` | [`screen-insets.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/screen-insets.mjs#L26) | 4 | 0 | 4 | `dart:ui.ViewConstraints.minWidth` |
| `zeroOffset` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L51) | 5 | 0 | 5 | `material.ReorderableListView.anchor` |

## 其他判定及待办


[取值选择](../../crates/dui-native-map/examples/bridge/surroundings/choices.rs)有直接表之外的 8 个不同键和 6 个操作。`animation` 是选择器命名空间。按样本记录实际 API。

| 入口 | 输入 |
| --- | --- |
| [`byAnimation`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L44) | `animation` |
| [`byAppearance`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L24) | `cupertino.CupertinoDynamicColor` |
| [`byProgress`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter-choices.mjs#L27) | `animation.Tween` |
| [`byShade`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L36) | `material.MaterialColor`, `material.MaterialAccentColor` |
| [`bySystem`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L47) | `dart:ui.SystemColorPalette` |
| [`byTheme`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter-choices.mjs#L24) | `material.ThemeData`, `material.ColorScheme` |

[绘制](../../scripts/platforms/drawing.mjs)包含 38 个 Flutter ID 和 25 个[操作](../../rules/input/drawing.v1.json)。两个已有判定的着色器回调与样式表重合，其余 36 个在表外。上下文、选择和绘制三组共 473 个不同键。其中 47 个键在 3,740 种样式写法之外，含值选择器。分析单位不同。

| 操作 | 输入 |
| --- | --- |
| `arc` | `dart:ui.Canvas.drawArc` |
| `background` | `rendering.RenderEditable.painter` |
| `calls` | `widgets.SnapshotWidget.painter` |
| `circle` | `dart:ui.Canvas.drawCircle` |
| `clipPath` | `dart:ui.Canvas.clipPath`, `dart:ui.Canvas.clipRRect`, `dart:ui.Canvas.clipRSuperellipse`, `rendering.ClipPathLayer.clipPath`, `rendering.ClipRRectLayer.clipRRect`, `rendering.ClipRSuperellipseLayer.clipRSuperellipse`, `rendering.ClipRectLayer.clipRect` |
| `clipRect` | `dart:ui.Canvas.clipRect` |
| `color` | `dart:ui.Canvas.drawColor`, `dart:ui.Canvas.drawPaint` |
| `concat` | `dart:ui.Canvas.transform` |
| `contentMask` | `rendering.RenderShaderMask.shaderCallback`, `rendering.ShaderMaskLayer.shader`, `widgets.ShaderMask.shaderCallback` |
| `foreground` | `rendering.RenderCustomPaint.foregroundPainter`, `rendering.RenderEditable.foregroundPainter`, `widgets.CustomPaint.foregroundPainter` |
| `image` | `dart:ui.Canvas.drawImage`, `dart:ui.Canvas.drawImageRect` |
| `line` | `dart:ui.Canvas.drawLine` |
| `oval` | `dart:ui.Canvas.drawOval` |
| `path` | `dart:ui.Canvas.drawPath`, `dart:ui.Canvas.drawRSuperellipse` |
| `points` | `dart:ui.Canvas.drawPoints` |
| `rect` | `dart:ui.Canvas.drawRect` |
| `restore` | `dart:ui.Canvas.restore` |
| `rotate` | `dart:ui.Canvas.rotate` |
| `roundRect` | `dart:ui.Canvas.drawRRect` |
| `save` | `dart:ui.Canvas.save` |
| `saveLayer` | `dart:ui.Canvas.saveLayer` |
| `scale` | `dart:ui.Canvas.scale` |
| `skew` | `dart:ui.Canvas.skew` |
| `translate` | `dart:ui.Canvas.translate` |
| `vertices` | `dart:ui.Canvas.drawVertices` |

将 7 个[内容操作](../../crates/dui-native-map/src/flutter/controls.rs)（`tabItems`、`lying`、`fieldLines`、`spelling`、`panels`、`treeRows`、`wheelBands`）与[控件映射](flutter-bindings.md)、[运动](flutter-motion.md)、[绘制行为](flutter-paint.md)及[语义动作](flutter-semantics.md)分开。此基准标识分派与实现位置。每个读取器、脚本、回调和渲染器内部的分支尚无共同迁移或执行判定。
