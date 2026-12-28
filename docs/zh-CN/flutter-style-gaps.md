[English](../en/flutter-style-gaps.md) | 简体中文 | [한국어](../ko/flutter-style-gaps.md)

# Flutter 样式候选与缺失路径

[核对每个键的读写两侧](flutter-registry-access.md) · [查阅全部候选](flutter-registry-fields.md)

[全部 23 条源码路径与测试引用](flutter-missing-paths.md) · [效果、条件与模型判断](flutter-missing-effects.md)

在 [e3d68e46b](https://github.com/de-novo/dui/tree/e3d68e46b60524d0e8c4a924b296f3079bc37d5f) 的[声明核查](flutter-roles.md)中发现 1,672 个样式候选，其中 23 个公开声明没有完全对应的[矩阵](../../rules/support-matrix.v1.json)路径。此处比较名称与源码目标。另行判定适用性、转换及可见结果。

早期摘要记录 3,269 个样式输入，其中值已完整 656 个、部分 2,612 个、目录缺失 1 个。只能核对加总。缺少当时的行 ID、版本和完整性定义。缺失条目标识仍未知。不可将两个总体相减或把该项归给下表。


## 筛选与文档对照


按 [dart_input](https://github.com/de-novo/dui/blob/e3d68e46b60524d0e8c4a924b296f3079bc37d5f/tools/check/src/inventory/classification.rs#L269) 检查非静态字段与写入成员。移除读取类型名末尾的问号，保留内部问号。限定 `material`、`cupertino`、`widgets`、`painting` 和 `rendering`。首条还包括 `dart:ui`。按顺序应用。

| 匹配 | 行 | 精确名称 |
| --- | --- | --- |
| 类型 | 1,464 | `Alignment`, `AlignmentGeometry`, `AxisDirection`, `BlendMode`, `Border`, `BorderRadius`, `BorderRadiusGeometry`, `BorderSide`, `BoxBorder`, `BoxConstraints`, `BoxFit`, `BoxShape`, `Clip`, `Color`, `ColorFilter`, `ColorScheme`, `CrossAxisAlignment`, `CupertinoDynamicColor`, `Decoration`, `DecorationImage`, `EdgeInsets`, `EdgeInsetsDirectional`, `EdgeInsetsGeometry`, `FilterQuality`, `FlexFit`, `FontStyle`, `FontWeight`, `Gradient`, `IconThemeData`, `ImageFilter`, `ImageRepeat`, `MainAxisAlignment`, `MainAxisSize`, `MaskFilter`, `MaterialAccentColor`, `MaterialColor`, `OutlinedBorder`, `PaintingStyle`, `ShapeBorder`, `StackFit`, `StrokeCap`, `StrokeJoin`, `StrutStyle`, `TextAlign`, `TextBaseline`, `TextDecoration`, `TextHeightBehavior`, `TextOverflow`, `TextStyle`, `TextTheme`, `TileMode`, `VerticalDirection`, `WrapAlignment`, `WrapCrossAlignment` |
| 状态类型 | 107 | `WidgetStateProperty<BorderSide?>`, `WidgetStateProperty<Color?>`, `WidgetStateProperty<EdgeInsetsGeometry?>`, `WidgetStateProperty<OutlinedBorder?>`, `WidgetStateProperty<TextStyle?>` |
| `int` 或 `double` 成员 | 101 | `borderWidth`, `crossAxisSpacing`, `disabledElevation`, `elevation`, `focusElevation`, `fontSize`, `highlightElevation`, `hoverElevation`, `iconSize`, `indicatorWeight`, `letterSpacing`, `mainAxisSpacing`, `runSpacing`, `strokeAlign`, `strokeWidth`, `wordSpacing` |

按[目录范围](../../scripts/platforms/catalog.py)和[连接键](../../tools/check/src/inventory/join.rs)核对固定[索引](flutter-index.md)。成员取全路径与类别 `16`。同文件的一对读写成员可共用键。有竞争定义时保留歧义。共有 1,670 种写法、1,666 条明确文档匹配。只有在这个子集中核实后者与导出检查一致。

仅作数量核对。`widgets.RawWebImage.fit` 和 `widgets.RawWebImage.alignment` 各有两处定义，产生 4 条歧义。`widgets.RenderWebImage.fit` 和 `widgets.RenderWebImage.alignment` 为 2 条文档缺失。6 条均排除在公开移动集合之外。


## 双向对照

| 候选 | `linked` | `bundle` | `noWrites` | `unconverted` | 无键 | 合计 |
| --- | --- | --- | --- | --- | --- | --- |
| 所选字段 | 1,373 | 47 | 30 | 92 | 0 | 1,542 |
| 共用所选读取路径的写入 | 78 | 3 | 8 | 12 | 0 | 101 |
| 键外 | 0 | 0 | 0 | 0 | 29 | 29 |
| 合计 | 1,451 | 50 | 38 | 104 | 29 | 1,672 |

采用[声明路径规则](flutter-declarations.md)。即使写入效果未知也可解析读取。反向核对的 3,740 个接收方写法含 1,542 个所选字段、101 条读取路径、`CircularProgressIndicator` 和 `LinearProgressIndicator` 的 2 个继承 `color` 写法与 2,095 个其他写法。

3,678 个唯一目标分为 1,542 个样式候选、1,457 个 `dart-member-effect-not-reviewed`、655 个 `screen-effect-not-reviewed`、55 条路径对应的读取快照外 23 个目标及 1 个与类型位置相同的 `BaselineOffset` 表示字段。即使矩阵已有记录，也需检查两个未核查组的实际消费者。


## 待查公开路径


含 22 个字段和 1 个写入。每行连接声明和对照场景。所有结果都需证据。路径可能由其他机制跟踪、与所选状态无关或仅在某一步不受支持。

| ID | 声明 | 类型 | 角色 |
| --- | --- | --- | --- |
| H01 | [`dart:ui.Paint.maskFilter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1589) | `MaskFilter?` | `appearance` |
| H02 | [`dart:ui.SystemColor.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1722) | `Color?` | `environment`, `appearance` |
| H03 | [`cupertino.CupertinoTextField.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L752) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`material.DropdownMenu.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L695) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`material.SearchBar.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1588) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`material.TextField.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L694) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`widgets.EditableText.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L1761) | `EdgeInsets` | `geometry`, `appearance` |
| H04 | [`material.ColorScheme.onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L840) | `Color` | `appearance` |
| H04 | [`material.ColorScheme.onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L889) | `Color` | `appearance` |
| H04 | [`material.ColorScheme.onError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L992) | `Color` | `appearance` |
| H04 | [`material.ColorScheme.onSurface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1017) | `Color` | `appearance` |
| H05 | [`material.PredictiveBackPageTransitionsBuilder.fallbackColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L56) | `Color?` | `time`, `appearance` |
| H05 | [`material.PredictiveBackFullscreenPageTransitionsBuilder.fallbackColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L139) | `Color?` | `time`, `appearance` |
| H06 | [`material.ScaffoldPrelayoutGeometry.minInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L729) | `EdgeInsets` | `geometry`, `appearance` |
| H06 | [`material.ScaffoldPrelayoutGeometry.minViewPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L739) | `EdgeInsets` | `geometry`, `appearance` |
| H06 | [`widgets.MediaQueryData.viewInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L506) | `EdgeInsets` | `environment`, `geometry`, `appearance` |
| H07 | [`rendering.RenderEditable.floatingCursorAddedMargin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1187) | `EdgeInsets` | `geometry`, `appearance` |
| H08 | [`rendering.ViewConfiguration.logicalConstraints`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L53) | `BoxConstraints` | `geometry`, `appearance` |
| H08 | [`rendering.ViewConfiguration.physicalConstraints`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L60) | `BoxConstraints` | `geometry`, `appearance` |
| H09 | [`widgets.InteractiveViewer.boundaryMargin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L189) | `EdgeInsets` | `input`, `geometry`, `appearance` |
| H10 | [`widgets.MediaQueryData.systemGestureInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L578) | `EdgeInsets` | `environment`, `geometry`, `appearance` |
| H11 | [`widgets.MediaQueryData.displayCornerRadii`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L850) | `BorderRadius?` | `environment`, `appearance` |
| H12 | [`widgets.SemanticsDebugger.labelStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L38) | `TextStyle` | `semantics`, `appearance` |

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| H01 | [遮罩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1589)省略、模糊、置空 | 考虑浮点精度回读样式及标准差，与图像滤镜分开比较遮罩边缘。 <a id="case-h01"></a> |
| H02 | [系统颜色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1722)有或无平台值 | 保留区分大小写的名称和 `isSupported`。平台返回空时需要调用处的回退证据。 <a id="case-h02"></a> |
| H03 | 各包装下[编辑器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4633)获焦，默认每边 20、0 与不对称，有无外层滚动 | 跟踪 `scrollPadding` 到光标展示区域。手柄大小可增大底部空间。祖先偏移与字段布局分别检查。 <a id="case-h03"></a> |
| H04 | [四个前景角色](https://github.com/de-novo/dui/blob/e3d68e46b60524d0e8c4a924b296f3079bc37d5f/rules/controls/flutter.v1.json#L69)，浅色、深色与每次只覆盖一个字段的显式配色 | 跟踪消费处及最终绘制。已有控件令牌可提供默认值。分别核实自定义值和禁用态解析。 <a id="case-h04"></a> |
| H05 | [返回手势](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L95)与代码返回，使用易区分的回退颜色 | 检查前进淡入及[全屏缩放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L171)回退背景，再对照手势进行中。Android 手势传递未确认。 <a id="case-h05"></a> |
| H06 | [Scaffold](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L3217)底部视图内边距 24，底部遮挡 0 转 300，开启与关闭调整 | 开启时 `minInsets.bottom` 和 `minViewPadding.bottom` 从 (0,24) 变为 (300,0)。关闭时均为 (0,24)。检查悬浮按钮实际位置。 <a id="case-h06"></a> |

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| H07 | [浮动光标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L2456)用默认 LTRB (4,4,4,5) 与 0 越过各边缘 | 按文本与框较小的范围限制，底部减去首选行高。另行比较编辑行为。 <a id="case-h07"></a> |
| H08 | [表面](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L41)默认值，再以倍率 3 固定物理大小 1,080 × 2,400 | 比较默认倍率 1 的 0 和 `fromView` 的逻辑 360 × 800。检查乘法后的物理约束。 <a id="case-h08"></a> |
| H09 | [平移边界](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L517)为 0、有限、全无限及单边无限 | 记录扩张子边界与变换。预计调试时拒绝单边无限。另核实全无限行为。 <a id="case-h09"></a> |
| H10 | [系统手势边缘](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L314)在倍率 3 下左侧物理 0 转 36，保持其他边距 | 核实订阅者和显式消费处的逻辑值 0 与 12。系统手势优先级需要设备验证。 <a id="case-h10"></a> |
| H11 | [视图半径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L361)为空、0 和倍率 2 的不等圆角 | 区分未知与直角，所给物理半径减半。检查[预测转场](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L531)回退。 <a id="case-h11"></a> |
| H12 | [调试器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L29)关闭、默认黑色字号 10 高度 0.8 开启、自定义样式 | 仅对照浮层文字。分开记录应用样式和语义标签内容。 <a id="case-h12"></a> |

H03 转交点有 [CupertinoTextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1621)、[DropdownMenu](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L1317)、[SearchBar](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1826) 和 [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1737)。更新判定前，对照固定源码检查[滚动约定](https://api.flutter.dev/flutter/material/TextField/scrollPadding.html)、[视图遮挡](https://api.flutter.dev/flutter/widgets/MediaQueryData/viewInsets.html)和[边界约定](https://api.flutter.dev/flutter/widgets/InteractiveViewer/boundaryMargin.html)。
