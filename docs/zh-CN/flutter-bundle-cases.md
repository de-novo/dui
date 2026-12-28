[English](../en/flutter-bundle-cases.md) | 简体中文 | [한국어](../ko/flutter-bundle-cases.md)

# Flutter 主题与样式场景

[结果](flutter-bundles.md) · [选择规则](flutter-bundle-controls.md) · [其他 UI 输入](flutter-bundle-extra.md) · [表格说明](flutter-bundle-fields.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

变更前后使用同一画面和实例。除案例要求改变的项之外，固定平台、视口、区域、资源、输入、时钟与动效设置。在首帧、变化中和稳定后记录选中的输入、解析值、约束、绘制与语义。分别比较模型所选值、缺失原因与渲染器。以下为**对照建议**，执行均为 `unverified`。

## FB01 · 对比度与亮度

为各个给定[主题](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L995)设置不同的表面色与文字色。在另一子树加局部主题进行对照。独立改变平台亮度与高对比度。在 `ThemeMode.light` 和 `ThemeMode.dark` 下切换平台时维持强制亮度。此构建器中 `system`、省略模式和显式 `null` 均采用平台亮度。对每个主题切换有效对象与缺省，再用显式 `null` 重复缺省情况。

| 有效亮度 | 高对比度 | 首个非空输入，其次 `ThemeData()` |
| --- | --- | --- |
| `light` | 0 | `fr1478 theme` |
| `light` | 1 | `fr1476 highContrastTheme` → `fr1478` |
| `dark` | 0 | `fr1474 darkTheme` → `fr1478` |
| `dark` | 1 | `fr1475 highContrastDarkTheme` → `fr1474` → `fr1476` → `fr1478` |

[`contrast`](../evidence/flutter/3.50.4/bundles/contrast.tsv) 的 `16` 种提供模式与上面 `4` 行组合为 `64` 种选择。在深色高对比度环境中依次移除 `fr1475` 和 `fr1474`。预期路径为 `ftm64 → ftm60 → ftm44`。可用深色主题优先于浅色高对比度主题。[根表](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/content.v1.json#L151)和[选择](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/resolution/theme.rs#L17)区分 `theme` 和 `darkTheme`。`18` 种需要这两者之外的高对比度输入。`17` 种需比较默认构造，`29` 种在强制模式下选中同名输入。

系统模式下[适配器](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/theme-arguments.mjs#L44)可保留第二种配色并核对其他事实。检查未读取项。每个高对比度输入有 `1,108` 条路径与对应普通输入的部位、状态和候选写入相同。比较时保留根 ID 与环境。

## 输入框、应用栏与图标

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| FB02 | [`InputDecoration.applyDefaults`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L4033) · `fp07451`。主题开启填充，字段先省略开关，再设置 `false`。对照有无局部提示方向。 | 显式开关保留。[`decoration`](../evidence/flutter/3.50.4/bundles/decoration.tsv) 中含 `hintFadeDuration` 的 `35` 个共同取值器用于默认值。`23` 个装饰专有名称包含 `hintTextDirection`。[Material 3 默认边框分支](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2265)在填充时考虑 `activeIndicatorBorder`。另一分支读取 `defaults.outlineBorder`。这 `2` 个主题专有键单独检查。 |
| FB03 | [`TextField`](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles.rs#L390)。对照省略装饰与空装饰。保留有效轮廓，分别改变标签、焦点、错误与启用状态。 | [选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2357)在启用、聚焦且出错时使用 `focusedErrorBorder`，禁用且出错时用 `errorBorder`。检查缺项时的后续选择。此处空装饰移除装饰器。[带标签的轮廓](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles/borders.rs#L39)需要实测缺口范围。检查动画进度和文字缩放。 |
| FB04 | [`AppBar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar.dart#L957) · `fp00186` 和 `fp00905`。为 `appBarTheme.iconTheme.color` 与 `primaryIconTheme.color` 提供不同值。加入操作覆盖，再指定组件图标主题。 | 两条路径均指向 `AppBar/icon` 和 `color`。依次检查组件、应用栏主题与默认值给出的整体图标主题。操作先检查组件和主题的操作覆盖。另追踪后代覆盖与实际图标着色。 |
| FB05 | [`Icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L267) · `fp00185`。提供大小 `24` 并启用主题缩放。组件开关依次省略、`false`、`true`。先用线性系数 `1` 与 `1.5`，再用非线性缩放。 | 仅在缩放生效时 `1.5` 对应 `36`。比较字形大小与可用边界。`fr3295` 有 `125` 条 `noWrites` 路径。[组合规则](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/paired-facts.mjs#L16)在启用时要求有限系数。拒绝二次缩放或猜测非线性结果。 |

## 状态解析与实际类型

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| FB06 | [`ElevatedButton.icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L395) · `fp07332`。给定主题图标色与组件前景色。仅按下时返回局部图标色。分别释放、取消和禁用。在 Material 3 [`IconButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icon_button.dart#L742) 上重复。 | 普通按钮先检查两处图标色再检查前景色。图标按钮另测完全省略图标颜色属性。提升调整后前景色的条件取决于属性本身。存在解析器但返回空值需另测。检查回调及下一帧。 |
| FB07 | [`NavigationBar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_bar.dart#L440) · `fp08152` 与 [`NavigationDrawer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_drawer.dart#L276) · `fp08179`。选择、禁用并恢复同一目的地。禁用图标返回空值。 | 检查选中、空集与禁用状态集。栏会准备三组。抽屉在解析前按启用状态选择集合。确认显示的默认值和分支。单次调用无法确定绘制的图标。 |
| FB08 | [`CupertinoMenuItem`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L2391) · `fp00059`。按下，跨项移动，在项外松开。另试取消和改变亮度。 | 分开记录 `dragged` 与 `pressed`、先后顺序、[装饰结果](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L2537)、动态颜色、回调与关闭。通用控件别名可能掩盖菜单颜色差异。 |
| FB09 | [`SliverGridDelegateWithMaxCrossAxisExtent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L502) · `fp11449`。最大宽度 `100`，列间距 `10`。可用宽度 `0`、`219`、`220`、`221` 分别与固定 `2` 列对照。 | 在有限的纵向网格约束下，按固定版本公式预期列数为 `1, 2, 2, 3`。在 `220` 时算得单元宽 `105`。`fb157` 缺少 `crossAxisCount`。检查实际边界、顺序和首个可见子项。 |
| FB10 | [`DecoratedBoxTransition`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L931) · `fp11522`。记录起始、中点与终点。比较圆角矩形、圆和 [`ShapeDecoration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/shape_decoration.dart#L172)。 | 读取 `value` 后检查类型。`fr2530` 期望 `BoxShape`，`fb152` 提供 `ShapeBorder`。另一根中的 `fp00017` 与 `fp00034` 均指向四个角。调试检查执行时拒绝[同时指定圆与圆角半径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_decoration.dart#L133)。单独验证裁剪。 |

[保留实例与帧](flutter-evidence.md) · [宿主对照](flutter-host-scenarios.md) · [组件案例](flutter-widget-runs.md)
