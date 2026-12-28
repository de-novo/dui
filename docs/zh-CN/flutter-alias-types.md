[English](../en/flutter-alias-types.md) | 简体中文 | [한국어](../ko/flutter-alias-types.md)

# Flutter 别名类型及值解析

[概览](flutter-sample-values.md) · [520 个样本](flutter-sample-index.md) · [重放](flutter-sample-controls.md) · [别名查询](flutter-alias-index.md)

[dui `7082ef944`](https://github.com/de-novo/dui/tree/7082ef944dca12718ddb514effdbc495b482eb09) · [Flutter `3.50.4`](flutter-declarations.md)

**转换器别名复用规则。** 将定义样本归于某个接收者之前，先解析实际接收者的 SDK 值。2,251 个别名中，533 个只改变外层可空性，236 个还有其他差异。[索引](flutter-alias-index.md)包括全部写法，也涵盖[样本测试](flutter-fixture-style.md)跳过的别名。

## 解析声明的值类型

1. 在 [SDK 基准版本](flutter-declarations.md)取 2,568 个已连接写法及 49 个无直接写入的写法。在 482 个接收者声明上按所有者标记、所选声明标记及读写方向连接 SDK 成员。静态成员保留在声明所有者上。2,617 条路径对应 2,603 个声明位置。366 个定义中有 202 个是 2,251 个别名的 `as` 目标。
2. 用官方 Dart 3.14.4 的 analyzer 14.8.0 会话读取接收者代入类型参数后的接口成员类型。取 2,207 个实例字段、404 个显式取值器及五个静态成员的结果类型。`rendering.RenderTransform.transform` 取设值器的单个 `Matrix4` 参数，选定位置没有读取结果。按值位置对照 `widgets.Transform.transform`。
3. `A` 为别名值类型，`D` 为定义值类型。先检查分析器类型相等性。双向查询 `TypeSystem.isSubtypeOf`，再对两侧应用 `promoteToNonNull` 后重查。保留内层泛型实参、库身份及原始外层可空性。未运行表达式、构造或应用。

| 代码 | 此版本的类型关系 | 后续检查 |
| --- | --- | --- |
| E | `A = D` | 检查单位、默认值、状态、读写及目标。 |
| N+ | `A` 非空而 `D` 可空，非空类型相同。 | 定义侧的空值样例在别名侧需另取输入。 |
| N– | `A` 可空而 `D` 非空，非空类型相同。 | 追踪空值是否回退主题、继承或省略写入。 |
| S | 除去上述情况后，`A` 是 `D` 的严格子类型。 | 较宽的形状或对齐类型样本可能超出别名范围。 |
| S? | 移除空值后 `A` 才是 `D` 的严格子类型。 | 含六条 `EdgeInsets?`、两条 `EdgeInsetsDirectional?` 和两条 `ColorFilter?` 路径。保留方向或滤镜行为。 |
| X | 提升后双向均不成立 | 单独确认有效值来源。 |

## 核对样本测试范围

每个代码下别名各计一次。右列按符合条件的别名与样本行配对计候选。[目标与辅助输入条件](flutter-fixture-style.md)排除部分组合。只预测检查输入，不推断测试结果。

| 代码 | 别名 | 有候选 | 无候选 | 候选对 | 排除对 |
| --- | --- | --- | --- | --- | --- |
| E | 1,482 | 1,462 | 20 | 5,069 | 33 |
| N+ | 218 | 210 | 8 | 600 | 20 |
| N– | 315 | 313 | 2 | 883 | 8 |
| S | 54 | 54 | 0 | 388 | 0 |
| S? | 10 | 10 | 0 | 50 | 0 |
| X | 172 | 171 | 1 | 501 | 4 |
| 全部 | 2,251 | 2,220 | 31 | 7,491 | 65 |

## 追查其余 172 个别名

172 个别名中只有 `material.ScrollbarThemeData.thickness` 没有可用样本对照。可比较的样本仍可能从另一层已解析的值开始。为不同依赖分别设置对照。

| 别名 → 定义 | 别名 | 候选对 | 最小独立对照 |
| --- | --- | --- | --- |
| `WidgetStateProperty` → 值 | 111 | 401 | 按实际状态集合[解析](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L891)，结果为空时核查省略或回退规则。对照默认、悬停、聚焦、禁用及组合状态。 |
| 值 → `WidgetStateProperty` | 29 | 30 | 保留输入颜色或尺寸，检查消费它的状态与部位。单值无法证明多种状态。 |
| `Animation` → 值 | 14 | 34 | 检查固定帧、进度、反向和另一帧。[SlideTransition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L190)还需保留子节点尺寸及方向。 |
| `double` → `TextScaler` | 10 | 10 | 在多个输入字号上比较[缩放结果](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L45)。 |
| `BoxShadow` → `List<BoxShadow>` | 3 | 3 | 对照省略、空值、空列表及单项，再用两个重叠阴影检查顺序。 |
| `ImageFilterConfig` → `ImageFilter` | 2 | 2 | 取得[解析上下文](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image_filter_config.dart#L129)和所得滤镜后对照。 |
| `NavigationRailLabelType` → `NavigationDestinationLabelBehavior` | 2 | 2 | 分开检查符号名与选中状态，见下文反例。 |
| `dart:ui.TextStyle` → `painting.TextStyle` | 1 | 19 | 区分[引擎文本样式](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1741)与[框架文本样式](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L468)，对照实际样式区段与段落指标。 |

## 两处容易误判的相似性

7,491 个候选对照中有 317 个在别名侧使用枚举。将存档值与该枚举的实际成员对照，315 个名称匹配。另两个对 `material.NavigationRail.labelType` 和 `material.NavigationRailThemeData.labelType` 使用 [SM895](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L23864) 的[导航栏](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_bar.dart#L342)值 `alwaysHide`。[侧边导航](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1082)可选 `none`、`selected` 或 `all`。[转换器](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/rules/input/native.v1.json#L12719)在这条规则接受两种隐藏名称，因此即使提供另一枚举的标记，对照结果仍可能相同。

收起侧边导航，在各自接收者上分别从 `none` 与 `alwaysHide` 开始。再对照选择变化前后的 `selected` 与 `onlyShowSelected`。另查 `all` 与 `alwaysShow`。包含显式及继承的[侧边导航值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L480)。单独检查布局、标签透明度、提示及语义。展开前检查[扩展条件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L121)。

显示为 `TextStyle` 与 `TextStyle?` 的组合有两种关系。`widgets.AnimatedDefaultTextStyle.style` 使用框架类型，与 `widgets.Text.style` 只差可空性。[RenderErrorBox.textStyle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/error.dart#L127)采用引擎类型。相同显示组合同时出现在 `N+` 与 `X`，因此显示类型对有 174 个，加入关系后有 175 个。
