[English](../en/ios-visual-index.md) | 简体中文 | [한국어](../ko/ios-visual-index.md)

# iOS · 从索引项定位实际界面

[iOS UI](ios-ui.md) · [Apple 样本](ios-apple.md) · [输入键](../evidence/ios/navigation/inputs.tsv) · [分区](../evidence/ios/navigation/sections.tsv) · [索引快照](../evidence/ios/navigation/indexes.tsv) · [相关路径](../evidence/ios/navigation/related.tsv) · [上级文档核对](ios-owner-evidence.md) · [29 个场景](ios-member-scenarios.md)

**统计路径前先找控件。** [`toggleStyle(_:)`](https://developer.apple.com/documentation/swiftui/view/togglestyle%28_:%29) 在控件、视图基础和样式中重复出现。同一路径只跟踪一次。先只改样式，再只改值。核对[角色、外观与操作](ios-controls.md)。反向检查时，[错误提醒](https://developer.apple.com/documentation/swiftui/view/alert%28error:actions:%29)链接的[另一重载](ios-versioned-controls.md)未列在导航索引中。保留所选符号。

## 计数口径

2026-12-29 将 Apple 导航索引与 [`9a2f7fc37`](https://github.com/de-novo/dui/tree/9a2f7fc373d70b9c2b3950726f8190d3201a0b60) 文档进行对照。按所属模块计入指南、示例、类型和成员。相同路径在 Swift 与 Objective-C 中可能显示不同名称，不同路径也可能对应同一个导入符号。表中统计的是路径，无法据此确定 iOS 适用性或产品支持。

| 模块 · Apple | 仅 Swift | 仅 Objective-C | 两者 | 去重 | 已有响应 | 无对应响应 |
| --- | --- | --- | --- | --- | --- | --- |
| [SwiftUI](../evidence/ios/navigation/swiftui.tsv) · [S](https://developer.apple.com/tutorials/data/index/swiftui) | 7,226 | 0 | 0 | 7,226 | 1,866 | 5,360 |
| [UIKit](../evidence/ios/navigation/uikit.tsv) · [U](https://developer.apple.com/tutorials/data/index/uikit) | 2,130 | 1,366 | 9,319 | 12,815 | 2,441 | 10,374 |
| [QuartzCore](../evidence/ios/navigation/quartzcore.tsv) · [Q](https://developer.apple.com/tutorials/data/index/quartzcore) | 43 | 24 | 631 | 698 | 181 | 517 |
| 总计 | 9,399 | 1,390 | 9,950 | 20,739 | 4,488 | 16,251 |

40,795 个导航位置去重后剩 21,005 条路径。多出的 266 条为 3 个根和 263 个模块外链接。在 20,739 条中，4,158 条在所属语言索引内重复，2,669 条跨快照出现在多个分区。这些集合有交集，不能累加分区数。1,146 条路径至少有一处弃用标记。判定变化前检查语言和平台。

模块内的 4,488 份已有响应中，4,169 份指定 iOS 引入版本，155 份列出 iOS 但无版本，164 份无 iOS 条目。其余 16,251 条路径仍需相应层次的证据。一个分区可能链接到控件、工具或其他平台。从可达界面开始。

## 双向核对

| 起点 | 结果与下步核对 |
| --- | --- |
| [2,530](https://github.com/de-novo/dui/blob/9a2f7fc373d70b9c2b3950726f8190d3201a0b60/docs/evidence/ios/apple/availability.tsv) → [`inputs`](../evidence/ios/navigation/inputs.tsv) | 2,426 个键在模块内有主主题，2 个在快照中有外部链接，50 个只在其他来源有主主题。保留各替代声明的标识。其余 52 个有[单独证据](ios-input-relationships.md)，其中 2 个速度字段待查。 |
| [1,988](../evidence/ios/apple/members.tsv) → [108](ios-versioned-controls.md) | 原样本中 1,657 个主位置均指向已索引的路径。导航中缺失的 325 个样本主题全是替代形式，其中包括近期 108 个主题中的 19 个。排除前沿主链接检查声明组。 |
| 4,976 → 21,479 | 已有响应表中 4,488 条模块路径和 14 个外部链接与索引匹配。另保留 SwiftUI 的 386 个替代形式以及模块外 88 个已有主题。并集仅在 21,005 条之上增加缺失的 474 条。[宿主证据](../evidence/ios/entry/apple.tsv)中的 3 个 HTML 引用单列。 |

## 选择首个可见测试

将 132 个[分区根](../evidence/ios/navigation/sections.tsv)引向 23 项起始检查。这是调查顺序建议。核对实际成员、继承或转发值、当前视图和首个受影响的帧。数据不变，重复浅色与深色、默认与放大文字。记录初态、单次操作、首个变化、中断和全新复位。

### 首帧与导航

| `probe` | 固定初态后比较 |
| --- | --- |
| `entry` | 对照冷启动与恢复场景。检查窗口、顶层控制器、活动标签和首个可聚焦项。 |
| `identity` | 交换外观相同但标识不同的同级项。检查哪个保留状态、标签和命中目标。 |
| `present` | 打开、局部关闭、取消后返回。确定呈现者、覆盖次序、背景是否不可访问和焦点恢复。 |
| `bridge` | 保留父级并替换托管内容。比较子标识、建议尺寸、内缩调整和事件接收者。 |
| `change` | 改变一个绑定值再恢复场景。跟踪最先变化的标签、操作或顺序。排除无 UI 影响的存储。 |
| `environment` | 覆盖再移除子树外观。比较继承色调、对比度、文字和未受影响的同级项。 |

### 控件与操作

| `probe` | 固定初态后比较 |
| --- | --- |
| `control` | 对照点按、直接赋值和禁用时点按。区分勾选、选中、按下、启用和事件数。 |
| `collection` | 在选中项前插入行，滚出屏幕后返回。比较项目标识、复用内容、偏移和焦点。 |
| `command` | 将操作移入溢出菜单后禁用。比较快捷键、可见菜单状态和执行情况。 |
| `gesture` | 从内部按下，越界后取消。固定输入类型与坐标系。检查识别、滚动竞争和最终变换。 |
| `transfer` | 先提供匹配项，再提供无效项。区分预览、接收、行移动和取消。 |
| `access` | 分别合并和隐藏子项。使用屏幕阅读器比较朗读标签、值、操作、阅读顺序和可见边界。 |
| `focus` | 弹层或键盘可见时移除焦点字段。分别跟踪下一响应者、焦点环与辅助功能光标。 |

### 布局与像素

| `probe` | 固定初态后比较 |
| --- | --- |
| `geometry` | 约束同级项、改变优先级并旋转。检查建议和分配矩形、安全区及最终目标。 |
| `text` | 用混合文字与组字文本跨越换行边界。比较字体回退、基线、选择、插入点、截断和滚动。 |
| `paint` | 改变一个圆角、蒙版或图层。比较透明内容上的覆盖、描边、混合顺序、裁剪和命中区域。 |
| `motion` | 中断并反转转场。在相同时刻记录目标值、实际显示和下一次命中结果。 |
| `resource` | 固定框架，将资源在可用、延迟和缺失间切换。检查回退图像、倍率和固有尺寸。 |
| `surface` | 比较内容矩形、独立像素和遮挡。缺少底层内容时明确记录受影响图层的缺口。 |

### 范围检查

| `probe` | 固定初态后比较 |
| --- | --- |
| `handoff` | 只跟踪可见交接。记录应用帧、外部所有者、取消和返回。宿主无法显示系统视图时中间画面保持未观测。 |
| `platform` | 先核对 iOS 部署条件和实际目标。只跟踪影响该目标的共享声明。 |
| `legacy` | 确定实际项目的确切弃用符号与替代项。只比较该构建选中的路径。 |
| `context` | 从样例、文章或工具追踪到运行符号。创作工具和无关服务排除在视觉工作之外。 |

## 复现查找

使用[快照表](../evidence/ios/navigation/indexes.tsv)的响应 URL 和 SHA-256。逐个接口语言按文档顺序先父后子遍历，跳过 `groupMarker`。其余节点从 1 编号。只移除 `/documentation/` 前缀。保留选择子标点、重载后缀和教程路径。这些快照无需转换大小写。

| 列 | 含义 |
| --- | --- |
| `positions` · `sections` | 大写标签表示 Swift，小写表示 Objective-C。SwiftUI 的 Objective-C 树为空。后缀 `d`、`x` 标记该位置的弃用和外部标志。`S2108`、`S3254` 和 `S4775` 指向同一切换样式路径。分区为模块根的直接子项。`outside` 表示指向模块集合之外的顶层链接。 |
| `swift` · `occ` · `via` | 模块路径只读取所属模块中的类型。保留位置列表中的外部引用。其他链接取引用方索引。`via` 保留声明组。`-` 表示该字段缺值。 |
| `prior` | [O](../evidence/ios/apple/owners.tsv) · [N](../evidence/ios/apple/nested.tsv) · [G](../evidence/ios/apple/guides.tsv) · [Y](../evidence/ios/apple/symbols.tsv) · [M](../evidence/ios/apple/members.tsv) · [C](../evidence/ios/apple/cases.tsv) · [V](../evidence/ios/apple/values.tsv) · [I](../evidence/ios/apple/indirect.tsv) · [H](../evidence/ios/entry/apple.tsv) · [R](../evidence/ios/relationships/topics.tsv) · [D](../evidence/ios/versions/topics.tsv) |
| `iOSEntry` | 读取已有主题响应的引入版本。`listed` 表示未注明版本，`no-entry` 表示无 iOS 行。不得根据索引或读取索引的系统推断支持或缺失。 |

未运行应用。区分[宿主](ios-host.md)、[独立参考](ios-projects.md)、[转换](mobile-model.md)和各渲染器。以上计数不改变支持判定。
