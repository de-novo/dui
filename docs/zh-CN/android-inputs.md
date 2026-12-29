[English](../en/android-inputs.md) | 简体中文 | [한국어](../ko/android-inputs.md)

# Android 输入与模型缺口

[屏幕](android-ui.md) · [控件](android-controls.md) · [模型](source-model.md) · [证据文件](../evidence/android/model/dui.tsv)

在 [`1c52849964d004075f88f1a973eb6bba32444f2a`](https://github.com/de-novo/dui/commit/1c52849964d004075f88f1a973eb6bba32444f2a) 的[矩阵](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/rules/support-matrix.v1.json)中，2,142 条已登记输入路径有 1,301 条可落到模型属性。目标属性用于定位待查转换。它本身无法证明来源识别、执行状态、实际值、渲染外观或无障碍行为。此处按规则路径统计。重载和状态组合需要另行试验。

## 双向追踪

| 指标 | Views / XML · `Android` | `Compose` |
| --- | --- | --- |
| 路径 · [Views](../evidence/android/model/views/paths.tsv) · [Compose](../evidence/android/model/compose/paths.tsv) | 661 | 1,481 |
| 有目标 / 无目标的定义 | 288 / 1 | 311 / 1 |
| 有目标 / 无目标的别名 | 140 / 7 | 562 / 1 |
| 组合 / 明确原因 | 120 / 105 | 166 / 440 |
| 有目标的路径 / 多目标路径 | 428 / 172 | 873 / 433 |
| 唯一输入与属性对 | 1,385 | 1,984 |
| 属性 / 影响几何 / 继承 | 163 / 100 / 47 | 190 / 102 / 55 |
| `writes.tsv` · [Views](../evidence/android/model/views/writes.tsv) · [Compose](../evidence/android/model/compose/writes.tsv) | 385 | 824 |

从 `input` 出发。按 `source` 和从 0 开始的 JSON `pointer` 找到[基础记录](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/rules/input/native.v1.json)或[平台组](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/rules/input/native-inputs/android.v1.json)。对别名保留部位、状态和所有者，再将 `alias` 连到 `definition`。按 `writeIndex` 顺序读取，解析选择器后才选分支。展开映射、镜像和额外目标。按[收集器](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/tools/check/src/matrix/sources.rs#L74-L109)规则，`directAlso` 只用于声明它的登记项。短横线表示字段缺失。类型、默认值或顺序有疑义时查固定版本的原始记录。

385 行和 824 行包括部分、条件与复合写入。Compose 的 14 个带选择器的写入展开成 28 行分支。示例包括父轴、滚动条方向和绘制样式。并集中的属性可能在当前状态下不生效。`flags` 列保留优先级、分组解析及赋值等选项。转换默认值可能不同于 SDK 默认值。

通过 [231 个属性](../evidence/android/model/concepts.tsv)和各系列表反向追踪 · [Views](../evidence/android/model/views/properties.tsv) · [Compose](../evidence/android/model/compose/properties.tsv)。共有 122 项重合，41 项仅有 Views 路径，68 项仅有 Compose 路径。名称相同无法保证单位、生命周期和布局一致。保留 `dp`、`sp`、像素、父约束和实际方向。

## 没有直接样式属性的输入

| 原因 | Views | Compose | 接下来核对 |
| --- | --- | --- | --- |
| `surroundings` | 80 | 96 | 查找主题、父项、继承值、位置或其他节点，记录选择环境。 |
| `component` | 0 | 116 | 追踪构造参数、内容槽、部位和控件状态。 |
| `layout-result` / `measure-code` | 0 / 0 | 60 / 35 | 记录实际测量、对齐线、约束和放置过程。 |
| `not-visual` / `not-a-style` | 13 / 2 | 54 / 51 | 检查下一操作、语义及可见后果。分开保留 `contentDescription` 和显示文本。 |
| `resource` / `context` | 6 / 2 | 9 / 17 | 解析变体、资源、当前所有者及主题链。 |
| `device` / `runtime-state` | 2 / 0 | 0 / 2 | 捕获实际窗口或活动运行值。 |

有原因的行中，Views 80 项、Compose 69 项另有 `separate` 规则，计数与上表重叠。先解析 `R.attr.textAppearance` 等组合，再确定有效值。另外，Views 的 8 条 `noWrites` 路径为着色模式，Compose 的 2 条为滚动条方向。值可以不直接写属性而影响分支选择。

## 独立核对属性值

[宿主值表](../evidence/android/model/host-values.tsv)按[矩阵顺序](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/tools/check/src/matrix/evidence.rs#L187-L228)把 690 条记录整理为 678 个平台与单元组合。[属性汇总](../evidence/android/model/host-comparisons.tsv)按每个组合最强的记录计数。直接匹配表示在已有证明的案例中移除该值后图像变化。等价匹配复用已验证图像。没有可见影响或不一致均不能证明匹配。

| 统计范围 | 属性 | 直接 | 等价 | 无可见影响 | 不一致 |
| --- | --- | --- | --- | --- | --- |
| Views | 31 | 39 | 351 | 3 | 0 |
| Compose | 24 | 31 | 244 | 10 | 0 |
| Views · 有输入路径 | 28 | 36 | 315 | 2 | 0 |
| Compose · 有输入路径 | 22 | 30 | 242 | 9 | 0 |

Views 中的 `overflowClipRadius`、`elevationUnderBox` 和 `pixelSnapping` 在该系列没有登记的属性路径，但有对比记录。Compose 中的 `pixelSnapping` 和 `flexShareRounding` 也如此。仅 `lineHeightMode` 和 `caretColor` 在两边同时具备输入链接与宿主记录。Views 的 `caretColor` 记录没有可见影响。分开测试隐藏光标和改变光标颜色。

[GPUI 表](../evidence/android/model/viewer.tsv)从 `properties.tsv` 的原始总数中按属性移除一个 `=unresolved` 标记。231 个属性中，174 个的已记录具体示例全部获得支持，53 个部分支持，4 个没有受支持示例。具体值的占位项仍计入分母。GPUI 示例可能采用其他工具包或 Chrome 的依据。这些数字无法确立 Android 一致性。

| 首先隔离的属性 | 支持 / 具体示例 | 独立试验 |
| --- | --- | --- |
| `fallbackFontSpacing` | 0 / 4 | 保持字体族不变，仅改变是否需要后备字体的条件。核对上伸、下伸、行框和裁剪。 |
| `slotPlacement` | 0 / 10 | 固定标签和图标。改变内容位置并检查所占空间、触摸边界和阅读顺序。 |
| `tallScriptGlyphVariant` | 0 / 5 | 在同一行比较高字形文字和拉丁文字，记录实际选中的字体与基线。 |
| `grainTexture` | 0 / 3 | 固定几何和输入，对比关闭效果的帧和多次开启效果的帧。随机性或时间依赖仍不明时保留缺口。 |

区分声明与生效值。未解析的输入保留转换器的 `unresolvedStyle` 依据。模型无法表达的最终样式概念保存在 `unmodeledStyle` 中。无法绘制的值记录为渲染器缺口并注明原因。缺少观测则保持未验证。
