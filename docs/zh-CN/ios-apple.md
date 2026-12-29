[English](../en/ios-apple.md) | 简体中文 | [한국어](../ko/ios-apple.md)

# iOS 可用性与输入缺口

[iOS UI](ios-ui.md) · [Apple 版本](ios-host.md) · [SwiftUI 用例](ios-swiftui.md) · [UIKit 用例](ios-uikit.md) · [52 项复核](ios-input-relationships.md) · [iOS 27 条件](ios-versioned-controls.md) · [模块索引](ios-visual-index.md)

**判断可用性前先区分重载。** Apple 的 [`scaleEffect(_:anchor:)` 页面](https://developer.apple.com/documentation/swiftui/view/scaleeffect%28_:anchor:%29)展示 visionOS 的 `UnitPoint3D` 签名。关联的 [`UnitPoint` 形式](https://developer.apple.com/documentation/swiftui/view/scaleeffect%28_:anchor:%29-8licv)列出 iOS 13.0。同样，[`Toggle` 初始化](https://developer.apple.com/documentation/swiftui/toggle/init%28_:ison:%29)显示 16.0，而[另一签名](https://developer.apple.com/documentation/swiftui/toggle/init%28_:ison:%29-2qurm)列出 13.0。应以实际构建核实符号、约束和选定重载。

## 从仓库出发

[2026-12-29 基准](https://github.com/de-novo/dui/commit/8ced1633a02a37c3b3298572e94da63bbf2642fc)有 [2,530 个输入键](ios-inputs.md)。[可用性表](../evidence/ios/apple/availability.tsv)逐一保留。候选要求选定所属类型下的成员标题匹配，且关联文档标出 iOS。用这些数字选取检查项。无法由此判定整个 SDK 的完整性或运行结果。

| 步骤 | 结果 | 边界 |
| --- | --- | --- |
| [所属类型](../evidence/ios/apple/owners.tsv) · [首次对照](../evidence/ios/apple/reverse.tsv) | 574 份索引文档及合成名称 `SwiftUI.Sheet`。单一匹配 2,008 项，多匹配 14 项，嵌套所属类型 398 项，无直接匹配 110 项。 | 通过文档模块地址查询，保留原键中的 `SwiftUICore`。不能只按名称合并扩展和接收类型。 |
| [嵌套类型](../evidence/ios/apple/nested.tsv) · [第二次对照](../evidence/ios/apple/catalog.tsv) | 核对嵌套类型和弃用修饰索引后，2,388 项对应单页，17 项对应多页。119 项缺少标题匹配，6 项缺少所属页。 | 分别核查 `UIButton.Configuration` 和 `UIButton`。未列出的成员可能来自协议。 |
| [补充索引](../evidence/ios/apple/guides.tsv) · [主题](../evidence/ios/apple/symbols.tsv) | 通过旧索引和直接查询标题另找到 73 项。展开 2,498 个主链接后得到 2,590 个独立主题，其中 2,584 个列出 iOS。 | 2,478 个键有 iOS 候选。其中 64 个有多个 iOS 候选，105 个的所有 iOS 候选均标出弃用版本。检查部署目标和实际重载。 |

[52 个未直接匹配的键](../evidence/ios/apple/review.tsv)附有[间接线索](../evidence/ios/apple/indirect.tsv)。核查 47 个潜在协议关系、3 个手势结果字段和 2 个拼写差异。有模型目标的 17 项包括 16 个[形状路径](ios-swiftui.md#is23)及[状态栏输入](ios-uikit.md#iu21)。在独立确认前，控制流和源码标识仍未确认。

## 从 Apple 文档出发

抽取 [33 个分区](../evidence/ios/apple/sections.tsv)的直接符号主题，包括 11 组 `View` 修饰、7 个 SwiftUI 类型、9 个 UIKit 视图、控制器和控件类型及有直接条目的 6 个无障碍分区。加入 `otherDeclarations` 中列出的替代项，在[归属表](../evidence/ios/apple/members.tsv)保留关系。按 `topic` 去重并优先使用主行。相同的 `textContentType(_:)` 形式出现在多个链接中。

| 范围 | 主要 | 去重 | 列出 iOS | iOS 样式同名 | iOS 27 引入 |
| --- | --- | --- | --- | --- | --- |
| SwiftUI `View` | 774 | 1,038 | 907 | 227 | 100 |
| SwiftUI `Button`, `Image`, `ScrollView`, `Slider`, `Text`, `TextField`, `Toggle` | 135 | 202 | 201 | 31 | 0 |
| UIKit `UIView`, `UIViewController`, `UIControl`, `UIButton`, `UISwitch`, `UILabel`, `UITextField`, `UIStackView`, `UIScrollView` | 617 | 617 | 602 | 143 | 8 |
| UIKit `UIAccessibility*` | 131 | 131 | 131 | 0 | 0 |
| 合计 | 1,657 | 1,988 | 1,841 | 401 | 108 |

334 个替代主题中有 3 个也出现在主列表。独立主题中有 161 个重载组。iOS 主题中 84 个未列引入版本，28 个列出弃用版本。401 个同名页面对应 373 个不同样式键。不同名项可能属于[控件参数](ios-controls.md)、无障碍、回调效果、资源或未访问的分支。差额不能当作缺陷数量。

## 较新输入的核查顺序

[108 项 iOS 27 输入](../evidence/ios/apple/delta.tsv)在此范围内没有完全同名样式标题。其中 27.0 有 71 项、27.1 有 17 项、27.2 有 5 项、27.3 有 15 项。[26.5 基准](ios-host.md)无法判定这些项。`trial` 指向起始条件。扩展规则前核实每项声明。

1. 调整子框前比较[保留区](ios-uikit.md#iu20)、[分割布局](ios-swiftui.md#is18)和[栏位置](ios-swiftui.md#is19)。记录实际窗口和排除区域，包括存在的非矩形边界。

2. 对照实际接收者检查[滚动与侧滑竞争](ios-swiftui.md#is20)、选择和[系统呈现](ios-swiftui.md#is21)。暂缓无关服务。区分系统内容和应用响应。

### 阅读依据

使用[用例来源](../evidence/ios/apple/cases.tsv)及[补充值依据](../evidence/ios/apple/values.tsv)。对 `topic`，在 `https://developer.apple.com/tutorials/data/documentation/` 后附原路径和 `.json`，计算响应 SHA-256。`-` 表示缺项，`iOS=0` 表示该响应没有 iOS 元数据。`types` 和 `labels` 保留所示声明的类型和外部标签符号。省略约束，无法判定类型。元数据名称可能独立于平台发布而变化。所有用例结果均未验证。
