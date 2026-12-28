[English](../en/flutter-sample-controls.md) | 简体中文 | [한국어](../ko/flutter-sample-controls.md)

# Flutter 样式输入重放对照

[概览](flutter-sample-values.md) · [520 个样本](flutter-sample-index.md) · [别名类型](flutter-alias-types.md) · [别名查询](flutter-alias-index.md)

[dui `7082ef944`](https://github.com/de-novo/dui/tree/7082ef944dca12718ddb514effdbc495b482eb09) · [Flutter `3.50.4`](flutter-declarations.md)

逐对记录 SDK 版本、构造、省略值、实际接收者、帧、状态、父约束、单位和[模型写入](flutter-evidence.md)。比较原始事实与从 SDK 独立取得的值。以下是计算、源码预期或存档输出。宿主运行、像素一致性及平台判定仍未验证。

## 两种单位的透明度

[SM1001](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26283) 向 [OpacityLayer.alpha](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2147) 提供 `0.5`。存档 `opacity` 为 `0.00196078431372549`，符合 `0.5 / 255`。层要求可空整数。其设值器和[场景提交](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2161)均断言非空。`255` 可走仅偏移分支。

用 [SM1164](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30038) 作为单位区间输入。设一个子节点及 [RenderOpacity](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L893)，应用一次 [SDK 量化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L505)。除了下列数值，还要独立检查[是否绘制子节点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L962)和是否保留语义。

| `opacity` | `alpha` | `alpha / 255` |
| --- | --- | --- |
| 0 | 0 | 0 |
| 0.5 | 128 | 0.5019607843137255 |
| 1 | 255 | 1 |

## Sliver 重叠与命中顺序

[SM1027](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26910)、[SM1213](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L31231)、[SM1224](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L31658) 和 [SM1291](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33507) 保存 `3`，输出 `zIndex = 3`。[枚举](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L160)有两个具名选择。[ScrollView](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L125)、[常规](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/viewport.dart#L79)及[收缩适配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/viewport.dart#L395)视口均默认 `firstIsTop`。令标识为 `0–4` 的子节点重叠，固定滚动位置、增长方向、边界及重叠程度。

| `SliverPaintOrder` | [绘制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L1389) | [命中](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L1401) |
| --- | --- | --- |
| `firstIsTop` | [`4 → 0`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/rendering/viewport_test.dart#L2288) | [`0 → 4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/rendering/viewport_test.dart#L2333) |
| `lastIsTop` | [`0 → 4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/rendering/viewport_test.dart#L2306) | [`4 → 0`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/rendering/viewport_test.dart#L2356) |

链接指向 SDK 测试预期。命中检查特意允许多个子节点进入路径。若某个子节点终止传播，观测路径会变化。分开记录遍历顺序和实际首个接收者。父节点的单一深度常量无法确定这两个顺序。

## 弹性与滚轮约束

- [SM1121](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29292) 的 `flex.value = 1.5` 产生 `grow = 1.5`。[Flexible](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5951) 的 `flex` 为整数，默认 `1`，默认宽松适配。固定有界水平弹性布局、两个紧适配子节点和剩余 `300` 逻辑单位。对照系数 `1/2` 和 `2/2`，[分配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1251)为 `100/200` 和 `150/150`。另改为宽松适配，相同分配上限也可能留有余量。
- 将 [SM1020](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26811) 与 [SM1021](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26825)、[SM1146](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29775) 与 [SM1147](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29789)、[SM1155](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29911) 与 [SM1156](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29925) 配对。启用断言时，[透视边界](flutter-fixture-style.md)允许 `0.003` 和 `0.01`，拒绝 `0` 和 `1.5`。固定有效透视，分别改变放大倍数和放大开关。即使另一个写入产出数值，仍保留未解输出。

## 初始状态及后续观测

| 输入 | 对照步骤 | 分开记录 |
| --- | --- | --- |
| [SM1008](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26401) · [SM1106](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29018) | 两者都保存假和透明 `caretColor`。省略参数时，[EditableText](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L996)从 `readOnly` 的反值开始。[RenderEditable](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L364)缺少通知对象时创建初始为假的对象。 | 比较显式假、省略和显式真。再检查焦点、选择变化、闪烁时点及[传递的通知对象](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L6024)。 |
| [SM1292](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33521) · [SM1293](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33542) | 在隐藏输入上切换 `maintainSize`。保留尺寸时，启用断言的[构造](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L246)还要求 `maintainAnimation` 和 `maintainState` 为真。存档记录未提供这两项。 | 先用显式有效组合，再用默认补全后无效的组合。对照替换子树、保留状态、尺寸、焦点、语义和命中。 |
| [SM912](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24235) | 按当前状态集合解析[开关轮廓](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L986)。分别改变选择和禁用状态。 | `2 dp` 只是候选值之一。保留空解析结果与主题回退。 |
| [SM1134](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29568) | 固定时间，对照没有动画和动画值为 `0.5` 时的[图像透明度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image.dart#L437)。 | 缺失时取 `1.0`。标量只记录一帧。 |
| [SM1282](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33303) | 在字号 `12` 和 `24` 下比较[无缩放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L32)、线性缩放和应用提供的缩放策略。 | 一个字号下的 `1` 无法证明另一字号的比例相同。保留换行与溢出。 |
| [SM864](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22702) · [SM988](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L25861) · [SM1244](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L32097) | 核查 `0` 的[居中](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart#L755)、`700` 的[字重](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L95)和 `10` 的[固定列](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L136)。 | 确认对象或策略、实际字面及几何。[弹性列](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L197)用相同数字表示比例。 |
