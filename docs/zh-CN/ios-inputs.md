[English](../en/ios-inputs.md) | 简体中文 | [한국어](../ko/ios-inputs.md)

# 从 iOS 输入到模型属性

[iOS UI](ios-ui.md) · [控件与面板](ios-controls.md) · [文件摘要](../evidence/ios/catalog/dui.tsv)

**从变化的像素、标签或操作开始。** 对隐藏的 UIKit 视图，先确认父级再查样式记录。`UIKit.UIView.isHidden` 在行或列中可指向 `display`，在框架容器内可指向 `visibility`。比较相邻项位置、焦点与命中区域。单个布尔值无法确定结果。

## 清单核对

在 [`708d5a14e574435f72e179472fb6dfd16d65799d`](https://github.com/de-novo/dui/commit/708d5a14e574435f72e179472fb6dfd16d65799d) 核对了全部 2,530 个 iOS [样式键](../evidence/ios/catalog/paths.tsv)与生成的属性及输入索引。按完整键去重，每行只有一个主角色。末尾列与角色有重叠。SDK 声明和控件参数分别标识。

| 模块 | 键 | 定义 | 别名 | 组合 | 原因 | 有关联属性 | 单独规则 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `SwiftUI` | 388 | 37 | 53 | 0 | 298 | 90 | 4 |
| `SwiftUICore` | 513 | 151 | 87 | 0 | 275 | 238 | 19 |
| `UIKit` | 1,468 | 255 | 295 | 102 | 816 | 549 | 12 |
| `QuartzCore` | 161 | 87 | 1 | 0 | 73 | 88 | 0 |
| 合计 | 2,530 | 530 | 436 | 102 | 1,462 | 965 | 35 |

1,068 项登记中有 529 项定义及 436 个别名具备目标。剩余定义 `UIKit.UIStackView.isLayoutMarginsRelativeArrangement` 对两个布尔值均没有写入项。先设置非零边距，测量排列的子视图再判断视觉影响。102 个组合汇集其他输入。单独解析实际给出的成员及其状态。

### 为何需要更多证据

| 原因 | 键 | 下一项观测 |
| --- | --- | --- |
| `not-visual` | 442 | 若影响下一操作、焦点、无障碍名称或结果界面，重新检查。 |
| `context` | 356 | 核实调用方状态、继承及选中分支，包括 `SwiftUICore.View.disabled(_:)`。 |
| `no-recipe` | 333 | 保留生效样式及来源。区分版本模型概念缺失和转换规则缺失。 |
| `component` / `element` | 154 / 77 | 追踪所属值或选中的子项，再核对顺序和标识。 |
| `resource` / `surroundings` | 69 / 22 | 确定资源及其特征或受影响的祖先。 |
| `layout-result` / `measure-code` / `runtime-state` | 3 / 2 / 2 | 采集测量值、应用回调结果或 `UIKit.UILabel.isEnabled` 等运行状态。 |
| `shorthand` / `device` | 1 / 1 | 在原条件下展开简写或固定实际设备。 |

35 条单独规则均已有原因。例如 `UIKit.UILabel.isEnabled` 选择 `disabledText`。比较禁用标签及禁用按钮时保留此分支。

## 重现关联

1. 使用 `paths.tsv` 的 `source` 和从 0 开始的 JSON `pointer`。`native` 指 `rules/input/native.v1.json`。`apple` 和 `apple-states` 对应 `rules/input/native-inputs/` 下的文件。追踪别名时保留 `on`、`part` 和 `state`。`-` 表示字段缺失。

2. 按定义、顺序及选择器检查 [909 个写入分支](../evidence/ios/catalog/writes.tsv)。[目标规则](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/tools/check/src/matrix/sources.rs#L81-L100)跳过 null 分支，保留继承字段，包含附加写入及镜像写入。可能属性是各条件的并集。观测实际生效的分支。

3. 按逗号拆分 `properties`，对输入及属性对去重。应有 1,972 对和 [240 个不同属性](../evidence/ios/catalog/properties.tsv)。965 项关联输入中有 351 项涉及多个属性。`UIKit.UIView.alpha` 指向 `opacity`。`SwiftUICore.View.opacity(_:)` 还记录 `opacityCompositing`。用部分透明的重叠子项检查分组合成。

[矩阵](../../rules/support-matrix.v1.json)中有 122 项属性影响几何，67 项具有 iOS 宿主对照字段，其中 `symbolRenderingMode` 和 `textLetterpress` 这 2 项有不一致记录。15 项属性的 GPUI 支持数为 0。这些是共享属性汇总，宿主计数可能来自另一输入。缺少对照、绘制不一致和不支持的值需要分别跟进。没有修改应用用例判定。
