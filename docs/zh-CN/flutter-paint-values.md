[English](../en/flutter-paint-values.md) | 简体中文 | [한국어](../ko/flutter-paint-values.md)

# Flutter 缺少对照的取值形式

[分析结果](flutter-paint-evidence.md) · [文本行与基线](flutter-paint-text.md) · [编辑与选区](flutter-paint-controls.md) · [界面场景](flutter-paint-cases.md) · [数据表说明](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

200 个属性中，157 个的已有具体样例均受支持，未测试的输入仍未知。其他 43 个有 774 个具体样例。按读取方式、选择分支和字面量核对 87 种直接写入方案。[`outputs`](../evidence/flutter/3.50.4/paint/outputs.tsv) 中的 147 个输出对应 90 个不同的属性与取值键。

| 形式核对 | 受支持 | 无正式依据 | 占位 | 合计 |
| --- | --- | --- | --- | --- |
| 直接候选 | 59 | 31 | 0 | 90 |
| 没有直接匹配 | 551 | 123 | 10 | 684 |
| 合计 | 610 | 154 | 10 | 774 |

59 个中只有 14 个采用 Flutter 依据。33 个使用通用对照，12 个使用其他宿主。即使 `length:dp` 一致，仍需检查大小、符号、字段条件、单位转换、部位、条件和优先级。无直接匹配的 133 个未支持样例包含 `elevation` 的 `rem` 与 `sp`。[Flutter 声明](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L12159)写入 `dp`。这两个单位本身没有提供更改 Flutter 抬升高度处理的直接依据。

## 需分别检查的 31 个具体值

`onlyNeg` 标出完全没有受支持具体样例的 5 个属性。`mixed` 表示两种结果都有。其他 28 个混合属性没有未支持的直接候选。每行通过 `pv` 查 [`cells`](../evidence/flutter/3.50.4/paint/cells.tsv)，通过 `ra` 查[写入方案](flutter-registry-writes.md)。

| 属性 | 分组 | ID | 取值 | 规则 | 原因 |
| --- | --- | --- | --- | --- | --- |
| `blendMode` | mixed | `pv2589–2601` | `plus`, `modulate`, `clear`, `source`, `destination`, `source-in`, `source-out`, `source-atop`, `destination-over`, `destination-in`, `destination-out`, `destination-atop`, `xor` | `ra031` | `upstream` |
| `elevationLight` | mixed | `pv2760` | `overhead` | `ra110` | `upstream` |
| `leadingDistribution` | mixed | `pv2780` | `proportional` | `ra272`, `ra383`, `ra390`, `ra606`, `ra616` | `upstream` |
| `lineStrutFontWeight` | onlyNeg | `pv2827` | `number` | `ra582–583` | `noWinner` |
| `lineStrutFontStyle` | onlyNeg | `pv2833` | `normal` | `ra584–585` | `noWinner` |
| `lineStrutFontStyle` | onlyNeg | `pv2834` | `italic` | `ra585` | `notUsed` |
| `lineStrutLineHeight` | mixed | `pv2840` | `normal` | `ra586` | `upstream` |
| `lineStrutLeading` | mixed | `pv2845` | `font` | `ra588` | `upstream` |
| `lineStrutLeadingDistribution` | mixed | `pv2851` | `proportional` | `ra590` | `upstream` |
| `anchorPlacement` | mixed | `pv2982` | `auto` | `ra041`, `ra502` | `notUsed` |
| `scrollbarPlacement` | mixed | `pv2995` | `right` | `ra161`, `ra519`, `ra543` | `noWinner` |
| `scrollbarPlacement` | mixed | `pv2998–2999` | `top`, `bottom` | `ra161`, `ra519`, `ra543` | `notUsed` |
| `caretCornerRadius` | onlyNeg | `pv3262` | `length:dp` | `ra181` | `noWinner` |
| `selectionHighlightHeight` | mixed | `pv3284` | `auto` | `ra187` | `noWinner` |
| `caretLayer` | mixed | `pv3530` | `above-text` | `ra286`, `ra396` | `noWinner` |
| `selectionHandles` | onlyNeg | `pv3622–3623` | `drops`, `pins` | `ra398–401` | `notUsed` |
| `selectionHandleColor` | onlyNeg | `pv3627` | `color` | `ra190` | `notUsed` |

`upstream` 保留前置断言失败（18），`noWinner` 表示有宿主记录但无可用对照（6），`notUsed` 表示没有宿主记录（7）。包括 `onlyNeg` 全部 7 个在内的 13 个值见[行度量](flutter-paint-text.md)和[编辑](flutter-paint-controls.md)。

## 弹窗位置、滚动条与抬升高度

| 控件 | Flutter | dui |
| --- | --- | --- |
| [`OptionsViewOpenDirection`](https://api.flutter.dev/flutter/widgets/OptionsViewOpenDirection.html) | 默认 [`down`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L180)。[`mostSpace`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L609) 在扣除遮挡并变换到输入框坐标后比较空间。相等时向下。最大高度的下限为 `kMinInteractiveDimension`。 | [首选方向](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/anchor/preferred_side.rs#L22)中没有 `auto` 专用分支。另查[区域和备选](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/anchor.rs#L347)。溢出后翻转无法证明两边都容得下时会选空间较大的一边。 |
| [`ScrollbarOrientation`](https://api.flutter.dev/flutter/widgets/ScrollbarOrientation.html) | [省略](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L484)时，竖向跟随文字方向的末端，横向在下方。轴不匹配会触发调试断言。 | [位置](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/scrollbar_placement.rs#L24)的默认值也是竖向 RTL 在左、横向在下。先让滑块可见。删除默认方向前显式设置另一侧。分别检查预留空间与轨道。 |
| [`Material.elevation`](https://api.flutter.dev/flutter/material/Material/elevation.html) | [默认 0.0](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material.dart#L196)，断言要求非负。等抬升动画结束再用相同轮廓和阴影色比较。 | `ra110` 提供默认光源 `overhead`。[投影计算](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/light_shadow.rs#L191)要求高度和场景单位均为正。分别检查投影范围、色调和填充。 |

## 13 种图层合成运算

从 [`Paint.blendMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1456) 经 [`ra031`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L11319) 追踪到[合成运算](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/blend/operator.rs#L38)。[存档对照](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-layer-blend/README.md)在父级不透明度为 80% 时使用 [`saveLayer`](https://api.flutter.dev/flutter/dart-ui/Canvas/saveLayer.html)。保持源和目标顺序、透明区、组边界和裁剪不变。对单个图元应用运算需要单独比较。

[`blend`](../evidence/flutter/3.50.4/paint/blend.tsv) 覆盖存档 `modes` 和 `omitted` 在 390×844、1440×920 的 1×、2× 下共 52 个区域。批量省略后，两个引擎在全部 52 个区域中变化的像素位置相同。引擎间最大通道差有运算时为 2，省略时为 1。全部 4 个 `dstATop` 区域的邻域变化计数仍不同。[逐项删除记录](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-layer-blend/attribution.json)有分数，此处没有单独删除后的 52 幅窗口图。复核批量省略无法验证每项独立删除。全部 13 个键的[汇总判定](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/flutter-layers.test.mts#L148)仍待核实。
