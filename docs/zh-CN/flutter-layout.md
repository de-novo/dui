[English](../en/flutter-layout.md) | 简体中文 | [한국어](../ko/flutter-layout.md)

# Flutter 布局证据

使用 [3.50.4 固定资料](flutter-audit.md)和 [568638c37](https://github.com/de-novo/dui/tree/568638c37e5da9134dac06fdca498568f943c645) 的 DUI 规则。依次比较父约束、子项返回尺寸以及父项指定偏移。绘制、命中和语义边界分开保存。另见[滚动几何](flutter-scroll.md)、[文本指标](flutter-text.md)与[官方布局指南](https://docs.flutter.dev/ui/layout/constraints)。数值用例为将来验证推导的预期，本次没有实测。

## 描述布局的路径

对 [W16–W31](flutter-widget-scenarios.md) 分别统计构造参数和接收路径写法。直接路径使用该具体组件名。路径后的各列按[矩阵结果](flutter-declarations.md)划分直接写法。末列为额外的组件及上级路径对。要求接收者为解析后的基类型，继承成员以相同访问方式指向同一声明。

| ID | 类型 | 构造 | 参数 | 有直接路径 | 直接路径 | 目标 | 原因 | 其他 | 继承对 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| W16 | 9 | 13 | 54 | 9 | 25 | 19 | 6 | 0 | 0 |
| W17 | 7 | 7 | 39 | 6 | 21 | 16 | 0 | 5 | 3 |
| W18 | 7 | 7 | 42 | 4 | 14 | 11 | 2 | 1 | 20 |
| W19 | 8 | 14 | 82 | 8 | 26 | 22 | 4 | 0 | 0 |
| W20 | 7 | 8 | 52 | 6 | 29 | 23 | 6 | 0 | 0 |
| W21 | 6 | 6 | 23 | 4 | 11 | 8 | 1 | 2 | 0 |
| W22 | 5 | 5 | 13 | 0 | 0 | 0 | 0 | 0 | 0 |
| W23 | 5 | 10 | 82 | 5 | 12 | 10 | 1 | 1 | 0 |
| W24 | 6 | 7 | 48 | 4 | 10 | 6 | 2 | 2 | 0 |
| W25 | 7 | 14 | 251 | 5 | 17 | 6 | 8 | 3 | 26 |
| W26 | 6 | 19 | 121 | 5 | 6 | 1 | 4 | 1 | 0 |
| W27 | 6 | 6 | 19 | 4 | 5 | 3 | 2 | 0 | 0 |
| W28 | 5 | 5 | 36 | 2 | 6 | 2 | 3 | 1 | 7 |
| W29 | 4 | 4 | 14 | 2 | 3 | 1 | 2 | 0 | 0 |
| W30 | 5 | 5 | 29 | 4 | 11 | 5 | 5 | 1 | 0 |
| W31 | 4 | 6 | 75 | 3 | 17 | 12 | 2 | 3 | 0 |
| Σ | 97 | 136 | 980 | 71 | 213 | 145 | 48 | 20 | 56 |

额外 56 对中 34 对有目标。8 个组件复用已有的 30 个上级写法。`Row` 和 `Column` 各 9 个，`Center` 3 个，`Expanded` 2 个，`ListView` 与 `GridView` 各 9 个，`CustomScrollView` 8 个，`NestedScrollViewViewport` 7 个。97 种类型中 71 种有直接路径，另有 6 种仅有上级候选，20 种均无。上级匹配提示待核对的归一化方式。产品提供方实际输出的接收类型仍需验证。

按[参数流向](flutter-values.md)，980 处包括 257 个名称匹配、85 个声明字段匹配、19 个简单传递、12 个派生传递、604 个其他字段和 3 个其他用法。末尾 3 个为 [`Positioned.directional`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4992) 的 `textDirection`、`start` 和 `end`。先检查方向分支再决定物理边。名称或传递匹配不能证明端到端支持。

## 视图与环境

[`MediaQueryData` 输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L205)共 27 个，描述直接构造。[`fromView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L303) 使用视图与平台事实。保留实际覆盖链。按原像素比将物理长度转换一次为逻辑值。保留原始单位与参考视图。未知比率不可默认为 1。

| 输入 | 局部或继承默认值 | 核对 |
| --- | --- | --- |
| `size`, `devicePixelRatio` | `Size.zero`, `1.0` | 比较窗口、视图与局部尺寸。 |
| `padding`, `viewInsets`, `systemGestureInsets`, `viewPadding` | `EdgeInsets.zero` | 分开系统界面、键盘、手势保留与已消耗边。 |
| `textScaleFactor`, `textScaler` | `1.0`, `_kUnspecifiedTextScaler` | 分开旧输入与实际缩放函数。 |
| `platformBrightness`, `navigationMode` | `Brightness.light`, `NavigationMode.traditional` | 独立改变亮度与导航。 |
| `alwaysUse24HourFormat`, `accessibleNavigation`, `invertColors`, `highContrast`, `onOffSwitchLabels`, `disableAnimations`, `reduceMotion`, `boldText`, `supportsAnnounce`, `supportsShowingSystemContextMenu` | `false` | 逐个检查使用开关的组件与回退行为。 |
| `gestureSettings`, `displayFeatures` | `const DeviceGestureSettings(touchSlop: kTouchSlop)`, `const <ui.DisplayFeature>[]` | 记录触摸容差、铰链或折叠及选中分区。 |
| `lineHeightScaleFactorOverride`, `letterSpacingOverride`, `wordSpacingOverride`, `paragraphSpacingOverride`, `displayCornerRadii` | `null` | 区分无覆盖、显式零与给定值。 |

[`SafeArea`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/safe_area.dart#L112) 默认各边启用，最小值为零，通常使用内边距。每边取启用时的内边距或禁用时的零与指定最小值中的较大者。`maintainBottomViewPadding` 切换底部值的来源。检查消耗内边距后的后代媒体查询。`SliverSafeArea` 没有该开关。

## 盒尺寸与定位决策

[盒构造函数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L100)两个最小值默认 0，两个最大值默认正无穷。每轴端点非负且有序，实际子项尺寸须有限。用[调试校验](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L548)区分无界许可和强制无限结果。两端相同为紧约束，最小值为零是松约束。在 0 可同时成立。

| 类型 | 取值 |
| --- | --- |
| `painting.Axis` | `horizontal`, `vertical` |
| `painting.VerticalDirection` | `up`, `down` |
| `dart:ui.TextDirection` | `rtl`, `ltr` |
| `rendering.MainAxisSize` | `min`, `max` |
| `rendering.MainAxisAlignment` | `start`, `end`, `center`, `spaceBetween`, `spaceAround`, `spaceEvenly` |
| `rendering.CrossAxisAlignment` | `start`, `end`, `center`, `stretch`, `baseline` |
| `rendering.FlexFit` | `tight`, `loose` |
| `rendering.StackFit` | `loose`, `expand`, `passthrough` |
| `rendering.WrapAlignment` | `start`, `end`, `center`, `spaceBetween`, `spaceAround`, `spaceEvenly` |
| `rendering.WrapCrossAlignment` | `start`, `end`, `center` |
| `dart:ui.TextBaseline` | `alphabetic`, `ideographic` |
| `dart:ui.Clip` | `none`, `hardEdge`, `antiAlias`, `antiAliasWithSaveLayer` |
| `painting.BoxFit` | `fill`, `contain`, `cover`, `fitWidth`, `fitHeight`, `none`, `scaleDown` |

- [`Row`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5713) 与 [`Column`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5905) 固定 `Flex` 的轴。默认为 `start`、`max`、`center`、`down` 和间隔 0。需要时解析文字方向。[`Flexible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5948) 默认弹性 1 和松适配。[`Expanded`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6039) 固定为紧适配。分别查看[非弹性约束](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L873)、[无界诊断](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1103)和[空间分配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1197)。
- [`Stack`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4762) 默认使用 `AlignmentDirectional.topStart`、`StackFit.loose` 及 `Clip.hardEdge`。依适用的非定位子项或父边界确定[堆栈尺寸](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/stack.dart#L622)，再检查[定位偏移](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/stack.dart#L539)。区分几何溢出和子项外阴影。
- [`Wrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6098) 初始为横向，项间和行间距为零。核对扣除内边距后的可用行宽。[`Align`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2493) 默认居中，尺寸因子乘以子项尺寸。[比例盒](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3268)用可用空间约束子项。区分这两种基数。
- [`FittedBox`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2122) 默认 `contain`、居中且不裁切。对齐与裁切前比较[源矩形和目标矩形](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_fit.dart#L146)。绘制变换可能不改变父布局。

## 数值核对

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| G01 | 物理 `1080 × 2400`，像素比 3，固定物理尺寸改为比率 2。 | 逻辑 `360 × 800` 再变为 `540 × 1200`。另固定逻辑尺寸复测，分开布局与像素取整。 <a id="case-g01"></a> |
| G02 | 底内边距 0，视图保留 24，最小 8。切换底部保留再关闭该边。 | 应为 8、24 和 8。移除覆盖后检查嵌套内边距。 <a id="case-g02"></a> |
| G03 | 父宽 `[80, 160]`，通过约束盒请求 20、100 和 220。 | 宽为 80、100 和 160。使用无界最大值及限制盒复测，核实上限是否只用于无界轴。 <a id="case-g03"></a> |
| G04 | `Row` 宽 300，固定子项 60，两处间隔各 12，紧适配权重 1 和 2。 | 剩余 216 分成 72 和 144。末项改为松适配并选择 100，检查各对齐下剩余 44 的分布。 <a id="case-g04"></a> |
| G05 | 无界主轴下使用非零弹性子项。 | 调试时 `max` 或紧适配预期失败。以 `min` 和松适配复测有限子项。 <a id="case-g05"></a> |
| G06 | `Stack` 宽 240，给定 `start = 20` 和 `end = 30`，省略子宽。反转方向。 | 子宽 190。左边在 `ltr` 为 20，在 `rtl` 为 30。额外提供宽度作为反例。 <a id="case-g06"></a> |
| G07 | 两项各 48，间隔 4。可用宽设置为 99、100 和 101。 | 预计 2、1 和 1 行。先固定子项尺寸，再放大文字复测。 <a id="case-g07"></a> |
| G08 | 最大 240 的松约束下以因子 0.5 的 `Align` 包含宽 80 子项。与 `FractionallySizedBox` 对照。 | 前者父宽 40，可能溢出。后者子项收到紧宽 120。核对两者返回宽与偏移。 <a id="case-g08"></a> |
| G09 | 源 `200 × 100`，目标 `100 × 100`。比较居中完整适配和覆盖。 | 完整适配为 `100 × 50`，上留 25。覆盖映射从 50 开始的居中 `100 × 100` 源区域，另查实际溢出与裁切。 <a id="case-g09"></a> |
| G10 | 在紧 `120 × 120` 请求宽高比 2，然后用相同最大值的松约束复测。 | 紧盒仍为 `120 × 120`，松约束预期 `120 × 60`。双轴无界另作诊断用例。 <a id="case-g10"></a> |

## 核对 DUI 路径

从[注册输入](../../rules/input/native-inputs/flutter.v1.json)和[周边事实](../../rules/input/native-surroundings.v1.json)开始。G02 检查[边距计算](../../crates/dui-native-map/src/placement/viewport/insets.rs)的边选择和最小值。G03 在有界、无界与未知时检查 [`limitWhenOpen`](../../crates/dui-native-map/src/flutter/placement.rs)。缺少证据与已知无界须区别。

G04–G06 检查 `gap`、`grow`、`flexBasis`、最小值、`position` 与解析后的物理边。比较 GPUI 前，先把[共享布局](../../crates/dui-layout/src/engine/layout_pass.rs)与独立 Flutter 尺寸和偏移核对。宿主提供的输入解析依据不能同时成为相同计算的独立证据。只有最终边界时，报告几何比较，源码重建保留未确认。
