[English](../en/flutter-screen-effects.md) | 简体中文 | [한국어](../ko/flutter-screen-effects.md)

# Flutter 直接样式写入之外的界面影响

[表格](flutter-screen-fields.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**先找可见差异或缺失的操作。** 在 [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv) 定位准确的所属类型和成员，通过 [`families`](../evidence/flutter/3.50.4/effects/families.tsv) 打开相应行。需要上下文的转换从 [`bindings`](../evidence/flutter/3.50.4/effects/bindings.tsv) 查起。只处理所选界面实际使用的部位。

[登记表](flutter-registry.md)中的 905 项 `unconverted` 是源分类。部分已有上下文或绘制路径。其余描述内容、环境、几何或事件。本文在固定版本上提出对照，界面支持仍为 `unverified`。

## 查找具体对照

| 领域 | 检查 | 905 项中 | 规则输入 | 检查内容 |
| --- | --- | --- | --- | --- |
| [可用空间](flutter-context-boxes.md) | 22 | 81 | 81 | 系统边距、父级约束、标题空间、RTL |
| [滚动](flutter-context-scrolling.md) | 21 | 35 | 58 | 视口、标题栏、滚轮、滑块 |
| [绘制](flutter-context-paint.md) | 16 | 56 | 242 | 裁剪、图像、字体度量与缩放 |
| [控件](flutter-context-controls.md) | 15 | 44 | 46 | 焦点、选区、高度、浮层 |
| [部位](flutter-screen-parts.md) | 18 | 254 | — | 控件槽位、装饰、图标 |
| [取值](flutter-screen-values.md) | 18 | 178 | — | 组合值、范围、生效主题 |
| [状态](flutter-screen-states.md) | 18 | 182 | — | 生命周期、环境、几何和时间 |
| [操作](flutter-screen-input.md) | 11 | 75 | — | 触摸、键盘、辅助操作、显示文字 |

`FX01–74` 覆盖 427 个规则输入。其中 216 个在 905 项内，分布于 62 个操作。另保留 12 个操作以核对相关行为。`FI01–65` 覆盖其余 689 项，包括 2 个已有[绘制路径](flutter-screen-values.md#fi35)的蒙版回调。每个完整名称计一次，同一界面可能需要多项检查。

## 确定观察位置

| `when` | 输入 | 使用方式 |
| --- | --- | --- |
| `whenUsed` | 805 | 追踪实际使用方。保留来源、所选状态和部位，在实际位置核对结果。 |
| `geometryCheck` | 74 | 区分传入几何与布局后的测量。不得把预期矩形回填为预测值。 |
| `ownership` | 12 | 识别应用与系统各自的部分、操作及宿主边界。 |
| `defer` | 14 | 暂缓诊断数据、缓存上限、着色器预热和任务切换器元数据。仅在出现界面影响证据时重新检查。 |

原 `not-visual` 共 275 项，操作 71、布局 66、几何 47、时间 22、分支 22、绘制与资源各 10、环境 5、归属与内容各 4。加上前述暂缓的 14 项即全组。261 项仅在实际使用时检查。

## 选择模型依据

| `inspect` | 输入 | 首要依据与判定边界 |
| --- | --- | --- |
| `layout` | 372 | 保留父级限制、子项顺序、方向、轴及单位。计算边界对照独立测量。约束缺失可能使一轴待定。 |
| `paint` | 250 | 按部位与状态确定生效值。缺失样式概念留在 `unmodeledStyle`。用具体值检查绘制支持。 |
| `observe` | 74 | 标明矩形与行度量的来源和坐标系。未测得的量保持未知。 |
| `action` | 73 | 保留目标、启用状态、焦点、语义操作与下一所选状态。回调未观测时过渡待定。 |
| `branch` | 40 | 追踪实际槽位、路由或主题选择。对照空与已填分支。构建结果缺失时保留占位。 |
| `asset` | 27 | 核对资源键、倍率及所选帧。依据声明输入检查加载、失败与回退。 |
| `timeline` | 24 | 记录触发事件、采样时间和最终静止。中点无法确定终帧。 |
| `environment` | 15 | 视口、边距和显示特征随所选视图保存。物理换算需要已知倍率。 |
| `external` | 12 | 区分请求状态与系统实际结果。标记缺失表面，保留下层应用。 |
| `content` | 4 | 保留实际文字及槽位标识。分查可见截断和无障碍名称。 |
| `defer` | 14 | 仅在观测到 UI 依赖后纳入工作。 |

## 追踪一个差异

1. [图标大小变化](flutter-context-paint.md#fx67)。`SC078` 固定大小 20、状态和字体。比较倍率 1.5 开关前后。在盒宽、高和字号检查 30。与 SDK 对 20 的结果比较，非线性时再用另一基准大小。
2. [控件消失](flutter-context-paint.md#fx13)。判定不支持绘制前检查主动解除裁剪、替换、空间为零和离屏状态。分查下一触摸及[无障碍标签](flutter-screen-input.md#fi59)。
3. [标题栏变化](flutter-context-scrolling.md#fx41)。`SC099` 的最小高度是上下文，主输入为显示标记。固定标题并滚过阈值。比较帧时间、标题几何、不透明度及下方仍能触发的操作。

区分[声明](flutter-registry.md)、[宿主观测](flutter-host.md)、[转换](flutter-screen-fields.md)、[绘制](flutter-paint-evidence.md)和[独立对照](flutter-paint-cases.md)。两个查看器复用同一版本化模型。固定来源、状态、视图、时间与资源。记录不支持绘制的原因。单个样例通过无法证明整组支持。
