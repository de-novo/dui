[English](../en/flutter-paint-text.md) | 简体中文 | [한국어](../ko/flutter-paint-text.md)

# Flutter 更新前后的行度量

[分析结果](flutter-paint-evidence.md) · [核对取值](flutter-paint-values.md) · [编辑与选区](flutter-paint-controls.md) · [界面场景](flutter-paint-cases.md) · [数据表说明](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**将同一段落对照两次。** 先保留已挂载的段落并修改取值，再以相同取值启动新进程。分别保留恢复旧值和省略参数的情况。即使外框相同，基线也可能移动。

## 影响画面的输入及局限

[`StrutStyle`](https://api.flutter.dev/flutter/painting/StrutStyle-class.html)能独立于可见字形提供行度量。保留[可空字段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L300)、周围文本和实际字体。[`fr3668` 规则](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L16790)将空值视为缺失。提供对象时，默认值包括 `system-ui`、14 dp、`line-from-bottom` 和 `minimum`。`forceStrutHeight=true` 选用 `exact`。不要给每个文本节点都填上这些默认值。

| 值 | 固定版本中的条件 | 测量对象 |
| --- | --- | --- |
| `fontWeight` · `fontStyle` | [`FontWeight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L65) 断言范围为 1–1000。[读取规则](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/foundation/kinds.rs#L311)要求 1–1000 的整数。`ra582–585` 默认为 400 和 `normal`。单独保留 `italic`。 | [选定字面和缩放后字号](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/line_strut.rs#L48)、上升、下降和回退字体。 |
| `height` · `leading` | `ra586–589` 要求正高度配合分配方式，附加间距至少为 0。默认值为 `normal` 和 `font`。缺失字体度量时，间距可能无法解析。 | [自定义行度量](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/line_strut.rs#L82)需要字体族、大小、粗细、倾斜或行高之一。仅有间距不会进入该路径。 |
| [`leadingDistribution`](https://api.flutter.dev/flutter/dart-ui/TextLeadingDistribution.html) | `ra590` 将 `even` 映射为 0.5 并保留 `proportional`。分别记录段落和行的值。 | [间距分配与留白](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/line_strut.rs#L102)、行推进量、度量基线与实际字迹。 |

## 以逻辑像素计的首行基线

[Flutter 样例](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/scripts/platforms/flutter-host/test/strut_resets_test.dart#L53)包含三行字号 100 的文本，除 `paragraph` 外都单独指定行度量。[GPUI `28c7a2338`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-strut-resets/README.md)采用相同声明输入。此处将 [`frames`](../evidence/flutter/3.50.4/paint/frames.tsv) 中 390×844、1× 的值四舍五入至小数点后 4 位。文件保留两种尺寸和密度的原始精度。

| 样例 | 修改 | SDK 之前 | SDK 更新 | SDK 新启动 | GPUI 之前 | GPUI 设值 |
| --- | --- | --- | --- | --- | --- | --- |
| `paragraph` | `0.5 → proportional` | 105.0003 | 105.0003 | 120.0005 | 105.0003 | 120.0005 |
| `distribution` | `0.5 → proportional` | 105.7999 | 119.8542 | 119.8542 | 105.7999 | 119.8542 |
| `leading` | `0.3 → font` | 112.2999 | 82.2999 | 82.2999 | 97.2999 | 82.2999 |
| `height` | `1.5 → normal` | 105.7999 | 82.2999 | 82.2999 | 105.7999 | 82.2999 |
| `normal` | `italic → normal` | 83.7006 | 82.2999 | 82.2999 | 83.7006 | 82.2999 |
| `italic` | `normal → italic` | 82.2999 | 83.7006 | 83.7006 | 82.2999 | 83.7006 |
| `weight` | `400 → 700` | 82.2999 | 100.7004 | 100.7004 | 82.2999 | 100.7004 |

- `paragraph` 的 `given` 与 `cold` 所记录的输入树相同。只有这一项在两种 SDK 画面间有差异。每种宽度下 1× 相差 2,529 像素，2× 相差 8,802 像素。原因未明。SDK 的 28 次恢复均回到初始像素。
- `leading` 更改前两边行推进量都是 133，基线却相差 15 像素。仅删除 `font` 仍保留字体间距。保留旧值再移除优先值才能显示差异。
- `weight` 的 400 与 700 共用一个数值单元。在有序对照中删除该单元会露出文本的字重。仅凭画面无法辨别相同字迹来自哪个声明。

## 存档窗口一致情况

| [`strut`](../evidence/flutter/3.50.4/paint/strut.tsv) | 外框 | 宽度 | 推进量 | 基线 | 高度 | 像素相同 | `visible=0` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `control` | 28/28 | 84/84 | 56/56 | 72/84 | 36/84 | 0/28 | 28/28 |
| `set` | 28/28 | 84/84 | 56/56 | 72/84 | 24/84 | 0/28 | 24/28 |
| `fresh` | 28/28 | 84/84 | 56/56 | 84/84 | 24/84 | 0/28 | 28/28 |
| `absentVsOmitted` | 20/28 | 84/84 | 40/56 | 48/84 | 36/84 | 0/28 | 16/28 |
| `restored` | 28/28 | 84/84 | 56/56 | 72/84 | 36/84 | 0/28 | 28/28 |
| `back` | 28/28 | 84/84 | 56/56 | 84/84 | 84/84 | 28/28 | 28/28 |
| `warmCold` | 28/28 | 84/84 | 56/56 | 72/84 | 84/84 | 24/28 | 24/28 |

[独立统计](flutter-paint-fields.md)采用几何绝对误差小于 0.001 的标准。即使 `fresh` 也有 RGB 差值超过 2 的像素，1× 为 999 个，2× 为 1,980 个。邻域容差 24 会掩盖这些差异。行度量高度与布局片段高度可能表示不同的量。连同实际行推进量一起保留两者。不能据此认定通用字体支持。
