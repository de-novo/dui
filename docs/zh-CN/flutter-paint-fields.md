[English](../en/flutter-paint-fields.md) | 简体中文 | [한국어](../ko/flutter-paint-fields.md)

# Flutter 对照表说明

[分析结果](flutter-paint-evidence.md) · [核对取值](flutter-paint-values.md) · [文本行与基线](flutter-paint-text.md) · [编辑与选区](flutter-paint-controls.md) · [界面场景](flutter-paint-cases.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

9 张 UTF-8 表，共 5,606 行数据。按制表符切分，保留 JSON 引号和键内空格。`-` 表示缺失或不适用。标志使用 1 和 0。数组从 0 开始，文件行从 1 开始。标识仅适用于此快照。未更改图像、产品文件或判定。

## 精确匹配取值

| 表 | 行 | 键与字段 |
| --- | --- | --- |
| [`properties`](../evidence/flutter/3.50.4/paint/properties.tsv) | 202 | 按有 Flutter 来源的[矩阵属性](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/support-matrix.v1.json)分组。`geometry`、`inherited` 和 `effects` 是元数据。`receivers` 计算[写入目标](../evidence/flutter/3.50.4/registry/destinations.tsv)，`nested` 计算[组合路径](flutter-bundle-fields.md)和属性对。47,760 对可能共享输入。`outside` 只计算额外的宿主键。 |
| [`cells`](../evidence/flutter/3.50.4/paint/cells.tsv) | 3,661 | `pv` 将含空格的完整键关联到 [GPUI](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/render/gpui.json) 和[前置对照](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/render/web.json)的位置。保留两个原因、[图像记录](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/fixtures/picture-verdicts.json)、采用来源和样例。805 个样例中的 `#` 指定 `cells` 的确切成员。属性表中 `first` 和 `last` 限定行范围。 |
| [`host`](../evidence/flutter/3.50.4/paint/host.tsv) | 520 | `ph` 将精确[宿主判定](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/fixtures/platform-verdicts.json)关联到 `pv`。仅按首个空格拆分。`top` 标记 Flutter 最强结果的全部并列项。`chosen` 标记采用的变体。`series` 按宿主与键统计共享的必需对照。两行 `textMask=text` 共享 8 项一致记录。 |
| [`outputs`](../evidence/flutter/3.50.4/paint/outputs.tsv) | 147 | 对混合或全部未支持的 43 个属性，逐个检查有目标的 [`case`](../evidence/flutter/3.50.4/registry/writes.tsv)。保留读取规则和分支、输出形式、匹配单元及接收者数量。`lookup` 保留输入键与字面量，`constant` 保留字面量，`reader` 只保留形式。 |

[汇总顺序](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/tools/check/src/column/mod.rs#L275)先检查未解析后缀，再查前置状态。这里只有前置状态为 `no-official-renderer-proof` 或图像一致时才允许[选择宿主](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/tools/check/src/column/mod.rs#L175)。按键排序，选择关联系列全部一致的首个合格变体。图像一致但无合格宿主时保留通用对照。[矩阵](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/tools/check/src/matrix/evidence.rs#L170)另按平台分组。此表对 Flutter 记录按 `direct`、`equivalent`、`noVisibleEffect` 排序。此快照没有 Flutter 判定为不一致的记录。

查阅相关记录的[声明](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/inputs/declarations/values.rs#L107)、[转换](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/foundation/convert.rs#L68)和[种类](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/foundation/kinds.rs#L249)。`dp signedDp positiveDp flutterBlurRadius` 对应 `length:dp`，`number positive nonnegative positiveInteger quarterTurns fontWeight` 对应 `number`，`rgba` 对应 `color`。对 `constant` 和 `keyword` 保留字符串或提取含单位的类型形式。`form` 只适用于筛选的属性。需另查最终生效值。

## 复核存档图像

每个物理像素取 RGB 通道绝对差最大值。`changed` 统计大于 0 的数量，`gt2` 统计超过 2 的数量，`peak` 为最大值，`delta` 为总和。`visible` 双向比较各通道与另一图像 3×3 邻域范围，向两端各扩 24。任一通道超出就将该像素计一次。[区域比较](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/picture-diff.mjs#L4)仍使用绝对位置和整个窗口的邻域。差异计数为 0 的含义取决于比较方法。

| 表 | 行 | 复现键 |
| --- | --- | --- |
| [`frames`](../evidence/flutter/3.50.4/paint/frames.tsv) | 280 | 使用[行度量存档](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-strut-resets/results.json)的 `index` 和 `frame`。核对了 490 个文件散列。`file` 和 `data` 相对于该目录。`pxHash` 是 PNG 文件散列。`rect` 为 x、y、宽、高。按行序列出度量。GPUI 基线从 `origin` 减去墨迹偏移。 |
| [`strut`](../evidence/flutter/3.50.4/paint/strut.tsv) | 448 | 28 组 × 16 次对照。按同一 `index` 选 `frameA`、`frameB`。`archived=1` 表示已有对照。每组复核 12 对，新增 4 对。`rect` 为匹配标志，其余度量为 3 行或 2 个推进量中的匹配数。 |
| [`blend`](../evidence/flutter/3.50.4/paint/blend.tsv) | 52 | 查[效果记录](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-layer-blend/attribution.json)的 `index`、节点和 `facts.jsonl` 的 `active` 与 `deleted` 行。核对了 12 个输入散列。`area` 乘 `dpr`。分别对照两引擎有运算和省略时的画面。`effect` 为批量移除时变化的位置数，`positions` 为掩码一致标志。`singleVisible singlePeak controlPeak` 保留原有分数。 |

前缀 `n` 表示 SDK。`before given restored` 使用同一段落，`cold` 为直接以新值启动，`absent` 为 SDK 省略。前缀 `d` 表示 GPUI。除 `before given` 外，`omitted` 为直接删除，`ordered` 为保留两项声明，`removed` 为从有序对照中删除。保留[输入和顺序的局限](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/strut-resets/models.mts)。

## 缺少完整图像集的分数记录

[`caret`](../evidence/flutter/3.50.4/paint/caret.tsv) 按 `line`、尺寸、倍率、模型、参照、UTF-16 偏移与外框关联[之前](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret/before.tsv)和[编辑](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret/editable.tsv)的 264 行。`change` 比较差异计数。末尾 5 列按窗口和模型关联 16 条[圆角分数](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret-proof/corners.json)。半径使用物理像素。两项红色误差对应绘制和圆面积估计。

[`order`](../evidence/flutter/3.50.4/paint/order.tsv) 有 32 项[顺序分数](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret-proof/layers.json)。`changed` 比较两个 SDK 状态。按顺序读取 [5 项差异](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/flutter-caret-proof/layers.mts#L82)。只有 `over` 与上层比较。`implicit under removed bare` 与下层比较。这些计数无法定位差异。
