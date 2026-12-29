[English](../en/ios-owner-evidence.md) | 简体中文 | [한국어](../ko/ios-owner-evidence.md)

# iOS · 上级文档能证明什么

[导航索引](ios-visual-index.md) · [SwiftUI](../evidence/ios/owners/swiftui.tsv) · [UIKit](../evidence/ios/owners/uikit.tsv) · [QuartzCore](../evidence/ios/owners/quartzcore.tsv) · [来源](../evidence/ios/owners/sources.tsv) · [替代声明](../evidence/ios/owners/alternatives.tsv) · [成员依据](ios-screen-members.md)

**不能直接沿用上级类型的版本。** [`UIButton`](https://developer.apple.com/documentation/uikit/uibutton) 标注 iOS 2.0，而[配置属性](ios-control-inputs.md)标注 15.0。Objective-C 构造方法 `buttonWithConfiguration:primaryAction:` 在同一类型的替代主题列表中。测试标题、操作或高亮前确认确切成员、语言和构建目标。

## 重新核对 16,251 条路径

从 2026-12-29 [固定索引](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/docs/evidence/ios/navigation/indexes.tsv)中尚无旧响应的路径开始。在 [`9a4c69bcd`](https://github.com/de-novo/dui/tree/9a4c69bcd33d303fee9818c57b6e9e1d4e52cd01) 保留原计数。使用已有的 4,976 份响应、[控件核对](ios-control-inputs.md)新增的 51 份和 1,928 份所属类型、分区与嵌套页面。选取的 1,930 份中两份已在控件核对中。共有 6,955 份不同响应。

| `evidence` | SwiftUI | UIKit | QuartzCore | 合计 | 证据边界 |
| --- | --- | --- | --- | --- | --- |
| `response` | 776 | 1,124 | 78 | 1,978 | 路径自身的响应。读取本页平台条目。 |
| `main` | 4,256 | 2,177 | 43 | 6,476 | 在核对的分区中仅见于主主题列表。主语言也可能是 Objective-C。 |
| `override` | 0 | 483 | 24 | 507 | 仅见于替代主题列表。核对语言特定的选择子。 |
| `both` | 2 | 6,529 | 370 | 6,901 | 两种列表指向同一路径。保留各语言位置。 |
| `reference` | 61 | 29 | 2 | 92 | 仅在引用字典中出现。追踪到符号或所选实现。 |
| `index` | 265 | 32 | 0 | 297 | 仅有导航索引。不作 iOS 适用性或 API 判定。 |
| 合计 | 5,360 | 10,374 | 517 | 16,251 | 每条确切路径只计一次。 |

1,978 份响应中有 1,447 份注明 iOS 引入版本，162 份列出 iOS 但无版本，172 份仅显示其他平台，197 份无平台列表。仅有分区证据的 13,884 条路径出现于 21,438 处。算上已有响应路径的位置共 24,459 处。所属类型可能引用其他类型的成员，实际接收类型与重载仍需核对。

## 选择具体界面

用 `review` 选择调查方向。它记录下步检查的选择。同一证据在不同项目中可关联不同画面。每行都可参考[23 项分区检查](ios-visual-index.md)。

| `review` | 路径 | 首项判断 |
| --- | --- | --- |
| `receipt` | 1,978 | 读取实际角色、平台和版本。分区或协议可能指向多个控件。 |
| `screen` | 11,486 | 先检查潜在输入。计为案例前与项目关联。状态设置可能影响后续布局、辅助功能或下一事件。 |
| `legacy` | 770 | 所属位置带弃用标记。先确认实际调用、部署目标与替代项再比较呈现。 |
| `other-owner` · `other-host` | 590 · 289 | 检查 iOS 扩展或共享目标。无 iOS 的上级类型以及桌面、沉浸式或工具分区需单独证明适用性。 |
| `conditional` · `keyboard-code` | 433 · 181 | 生命周期、数据传输、存储与硬件只追踪到具体效果。记录按键对应的实际命令与目标。不扩展为设备服务清单。 |
| `type-support` · `guide` | 293 · 231 | 类型或宏由项目官方工具链确认。样例或文章需追踪到可执行输入后才检查视觉结果。 |

仅在导航中找到的 297 条路径包括其他宿主或工具 265 条、旧项 15 条、条件性设备输入 8 条、指南 8 条和类型依赖 1 条。`screen` 中 SwiftUI 有 3,377 条，UIKit 有 7,736 条，QuartzCore 有 373 条。其中 70 条有引用而无分区条目。使用默认值、范围和可用性前核对各自文档。

## 追踪所有关联的替代声明

从 6,955 份响应出发沿 `otherDeclarations` 追踪，直到没有新目标。[1,871 条链接](../evidence/ios/owners/alternatives.tsv)指向 585 个不同目标。导航索引已有 9 个，旧有响应补充 386 个。接下来 2 轮增加 189 个和 1 个。新增的 190 个中有 179 个列出 iOS。

190 个中有 189 个的 `sameForm` 指向外部标识以 `::OverloadGroup` 结尾的组。去掉后缀的标识、显示声明、标题、iOS 引入和弃用版本均匹配。保留两个标识。另有 12 条标注 iOS 27 的路径与[已统计的形式](ios-versioned-controls.md)匹配。按额外行为计入会重复计算显示声明。

| 来源 | 核对一项差异 |
| --- | --- |
| [`IO1225`](https://developer.apple.com/documentation/swiftui/layout/explicitalignment%28of:in:proposal:subviews:cache:%29) → [`IX034`](https://developer.apple.com/documentation/swiftui/layout/explicitalignment%28of:in:proposal:subviews:cache:%29-3iqmu) → [`IX035`](https://developer.apple.com/documentation/swiftui/layout/explicitalignment%28of:in:proposal:subviews:cache:%29-8ofeu) | 在原点不为零的父级中使用自定义布局。分组和末链接显示水平对齐参考线，中间链接是竖直参考线。两者标注 16.0。先只改变竖直位置，再只改变水平位置。比较受影响轴上的父级定位及子项相对位置是否不变。对照 `nil` 与显式 0，再放大文字复测。 |
| [`IO4169ov4.1`](https://developer.apple.com/documentation/uikit/uibutton) | 从有配置和主操作的 Objective-C 按钮开始。替换配置、禁用再恢复。对照 Swift 案例比较实际接收者、标题、图像、生效色调、启用状态和操作派发。检查两条入口是否产生重复可见控件。 |
| [`IS22`](ios-input-relationships.md) · [Apple](https://developer.apple.com/documentation/updates/swiftui) | [2023-06手势记录](../evidence/ios/owners/updates.tsv)确认缩放和旋转提供速度信息。具体成员声明、类型、单位和采样时刻待核对。固定距离，改变速度。分别比较最终变换、取消和后续动作。位置一致无法验证速度。 |

## 复核条目

[来源表](../evidence/ios/owners/sources.tsv)中 `IO` 标识已保留的响应，`platformEntry` 为自身 iOS 元数据。`nearestOwner` 指路径中最近的已保留上级项，`ownerEntry` 属于该页。`listed` 指 iOS 未标引入版本，`other` 指平台列表无 iOS，`no-platforms` 指没有列表。`-` 表示字段缺值。`IX` 标识追加的替代声明。在 `https://developer.apple.com/tutorials/data/documentation/` 后拼接 `topic` 和 `.json`，核对 SHA-256。

`sections` 依次表示来源 ID、语言（`s` 为 Swift，`o` 为 Objective-C）、列表（`m` 为主列表，`v` 为 `variantOverrides` 中的替代列表）、从 1 开始的分区号和项目号。`reference` 需直接核对该响应的引用。这些是静态线索。[执行、模型转换和两个渲染器](mobile-comparison.md)需要分别举证。未运行应用。
