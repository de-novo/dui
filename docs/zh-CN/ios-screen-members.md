[English](../en/ios-screen-members.md) | 简体中文 | [한국어](../ko/ios-screen-members.md)

# iOS · 找出影响画面的声明

[iOS 屏幕](ios-ui.md) · [所属类型核对](ios-owner-evidence.md) · [输入差异](ios-member-inputs.md) · [29 个场景](ios-member-scenarios.md) · [宿主](ios-host.md)

**排除画面之前先核对重载。** [`List`](https://developer.apple.com/documentation/swiftui/list/init%28selection:content:%29) 的分组页面 `IMS1570` 对必须保持选择的声明标注 macOS。可选单选绑定 [`Binding<SelectionValue?>?`](https://developer.apple.com/documentation/swiftui/list/init%28selection:content:%29-1pisz) 和多选绑定 [`Binding<Set<SelectionValue>>?`](https://developer.apple.com/documentation/swiftui/list/init%28selection:content:%29-4sffx) 都列出 iOS 13.0。先记录应用实际选择的声明，再比对[选择和复用](ios-member-scenarios.md#im08)。

## 核对的 11,486 条路径

从 [`c584e2e65`](https://github.com/de-novo/dui/commit/c584e2e65c8828d0fdf323bfd58c409648545622) 的 [16,251 条路径](ios-owner-evidence.md)中只选取 `review=screen`。截至 2026-12-29 KST，每条选中路径都有主题匹配且包含声明的 Apple DocC 独立响应。其余 4,765 条保留原分类。此为 [#2618](https://github.com/de-novo/dui/issues/2618) 在该日期的分析。未构建项目、启动实际窗口、转换模型、运行 GPUI 绘制或进行设备比对。

| 主题表 | 路径 | iOS 版本 | iOS 未注明版本 | 仅其他平台 | 无平台列表 | 晚于所属类型 |
| --- | --- | --- | --- | --- | --- | --- |
| [`SwiftUI`](../evidence/ios/members/swiftui.tsv) | 3,377 | 3,167 | 0 | 210 | 0 | 719 |
| [`UIKit`](../evidence/ios/members/uikit.tsv) | 7,736 | 6,926 | 758 | 44 | 8 | 1,258 |
| [`QuartzCore`](../evidence/ios/members/quartzcore.tsv) | 373 | 353 | 9 | 11 | 0 | 27 |
| 合计 | 11,486 | 10,446 | 767 | 265 | 8 | 2,004 |

末列与版本数重叠。只比较数字形式的引入版本。7,452 条相同，2,004 条晚于所属类型，0 条早于所属类型。另有 990 条仅成员有版本，323 条仅所属类型有版本，717 条双方都没有。原表中的所属项可能是外层类型或分区。需按实际 SDK、部署目标和调用点核实可用性。

[23 项检查](ios-visual-index.md)允许重叠。10,465 条路径有 1 项，945 条有 2 项，76 条有 3 项。例如 187 条只同时具有 `control` 和 `text`。标签帮助选择下一项比对。间接输入或设备专用输入只在影响可见元素、无障碍、执行或下一操作时追踪。

## 按语言读取声明

| 声明表 | Swift | Objective-C | 参数表 | 位置 | 显式默认值 |
| --- | --- | --- | --- | --- | --- |
| [`swiftui-forms.tsv`](../evidence/ios/members/swiftui-forms.tsv) | 3,378 | 0 | [`swiftui-arguments.tsv`](../evidence/ios/members/swiftui-arguments.tsv) | 3,235 | 640 |
| [`uikit-forms.tsv`](../evidence/ios/members/uikit-forms.tsv) | 6,730 | 6,375 | [`uikit-arguments.tsv`](../evidence/ios/members/uikit-arguments.tsv) | 8,408 | 292 |
| [`quartzcore-forms.tsv`](../evidence/ios/members/quartzcore-forms.tsv) | 367 | 335 | [`quartzcore-arguments.tsv`](../evidence/ios/members/quartzcore-arguments.tsv) | 342 | 3 |
| 合计 | 10,475 | 6,710 | — | 11,985 | 935 |

11,486 个基础外部标识符各不相同，其中 292 个是重载组。一个主题在同一语言下可有多条声明。保留平台专属声明，仅在声明标注为对应语言时计入替代语言。[排除的 1,347 条](../evidence/ios/members/variants.tsv)请求 `occ` 后仍是 `swift`。

| 记录 | 影响画面比对的区别 |
| --- | --- |
| `IMS0123` · [`Angle`](https://developer.apple.com/documentation/swiftui/angle/init%28_:%29) | 外层类型列出 13.0。此 `Angle2D` 初始化方法列出 visionOS。引用覆盖本身不能增加 Objective-C 初始化方法。 |
| `IMS0927` · [`isActivityFullscreen`](https://developer.apple.com/documentation/swiftui/environmentvalues/isactivityfullscreen) | 页面列出 iOS 16.1。区分含 iOS 的 Swift 声明与适用于 Mac Catalyst 和 macOS 的另一声明。实际活动呈现只与匹配声明比对。 |
| `IMU1531` · [`extraDark`](https://developer.apple.com/documentation/uikit/uiblureffect/style/extradark) | 平台元数据列出 tvOS。Objective-C 声明还列出 iOS。预期此模糊样式之前需取得目标证据。 |
| `IMU5266` · [`currentMode`](https://developer.apple.com/documentation/uikit/uiscreen/currentmode) | Swift 和 Objective-C 均有包含 iOS 的可写声明和适用 tvOS 的只读声明。核对模式切换请求时保留选定的声明。 |

17,185 条声明中，16,861 条在相应语言的元数据和声明中均列出 iOS，53 条仅声明列出，7 条仅元数据列出，264 条均未列出。遇到差异时复核所选声明。有些页面按平台拆分声明。参见[平台依据](../evidence/ios/members/platforms.tsv)。

## 区分重载与同一声明的另一地址

[`declarations.tsv`](../evidence/ios/members/declarations.tsv) · [`targets.tsv`](../evidence/ios/members/targets.tsv) · [`target-forms.tsv`](../evidence/ios/members/target-forms.tsv) · [`target-arguments.tsv`](../evidence/ios/members/target-arguments.tsv)

沿 301 个主主题的 `otherDeclarations` 条目查找。788 次关联指向 771 条不同路径，其中 3 条已在主集合中，分别是[进度指示器](ios-member-inputs.md)的 `IMS1908`、`IMS1909` 和 `IMS1910`。继续跟随同名关联，直到没有新路径。即使通过其他关联到达，也保留首次出现的层级。

第一轮新增 768 条路径，第二轮新增 285 条，第三轮新增 0 条。目标表包含这 1,053 条路径及直接或返回时到达的 9 条主路径。保留 1,062 条 Swift 声明、2,940 个参数位置、87 条排除的语言变体以及 12 条标有弃用版本的记录。19,002 条声明关联中，18,214 条来自新增路径。引用字典包含所有这些关联。另有 117 条同名引用单列。相邻声明可双向关联，同一路径只计一次。

| 表 | 核对规则 |
| --- | --- |
| [`declarations.tsv`](../evidence/ios/members/declarations.tsv) | 按引用声明的 `table`、`formRow` 和 `position` 找到 `toID`。`condition` 表示附带遵循条件。`sameDisplay` 对比引用方的标记文本与显示的替代声明。同一标签可能有不同约束。 |
| [`targets.tsv`](../evidence/ios/members/targets.tsv) | 保留已知目标的原标识符。`IMX` 指额外声明。读取目标自身响应和各语言声明。`exactLabel` 表示是否至少有一个传入显示文本与目标页的声明相同。不一致时回查目标正文。 |
| [`groups.tsv`](../evidence/ios/members/groups.tsv) · [`group-links.tsv`](../evidence/ios/members/group-links.tsv) | 对 292 个组分别保留直接关联和可达记录。外部标识符只移除 `::OverloadGroup`，同时比对标题、显示声明和已记录的 iOS 版本字段。全部匹配才在此标准下认定为代表声明。`relatedIOS` 统计合并重复项前两处均标注 iOS 的关联路径数。 |
| [`reference-only.tsv`](../evidence/ios/members/reference-only.tsv) | 对于相同父项和主题名，去掉末尾的重载后缀再核对引用。将没有声明关联的引用单列。合并记录前核实源标识符。 |

按上述标准每组有 1 条匹配的代表声明。292 条中 6 条已在主表，286 条位于新增路径。另有 6 条关联显示文本相同但标识符主体不同，继续分列。主平台列表没有 iOS 的 11 个组中，9 个可以到达两处均标注 iOS 的声明。其余 2 个不进入此次 iOS 选择。

[`DragGesture`](https://developer.apple.com/documentation/swiftui/draggesture/init%28minimumdistance:coordinatespace:%29) 的组和 [`IMS0710`](https://developer.apple.com/documentation/swiftui/draggesture/init%28minimumdistance:coordinatespace:%29-8ffe5) 显示相同的 17.0 声明。[`CoordinateSpace`](https://developer.apple.com/documentation/swiftui/draggesture/init%28minimumdistance:coordinatespace:%29-3804h) 变体标注 13.0 引入、27.3 弃用。两者都显示最小距离为 10。选择 [IM10](ios-member-scenarios.md#im10) 时使用实际坐标空间类型。部署判断留待项目编译器核实。

**核实复用单元格的来源。** 主路径的 110 条额外同名引用中，5 条指向原先归为 `legacy` 的[注册方式](../evidence/ios/members/registrations.tsv)。例如 [`IMU1955`](https://developer.apple.com/documentation/uikit/uicollectionview/register%28_:forcellwithreuseidentifier:%29-3vaho) 接收类，[`IMR0001`](https://developer.apple.com/documentation/uikit/uicollectionview/register%28_:forcellwithreuseidentifier:%29-6z6t4) 接收 `UINib`。虽有先前的导航标记，这 5 个响应没有明确的弃用版本。比对 [IM28](ios-member-scenarios.md#im28) 前确认实际注册方式、复用标识符、实例化单元格与可见内容。这些引用不计入 11,486 条主路径。

## 重现查询

[`dui.tsv`](../evidence/ios/members/dui.tsv) · [`notes.tsv`](../evidence/ios/members/notes.tsv) · [`variants.tsv`](../evidence/ios/members/variants.tsv) · [`platforms.tsv`](../evidence/ios/members/platforms.tsv)

| 步骤 | 查找依据的方法 |
| --- | --- |
| 1 · [Apple DocC](https://developer.apple.com/tutorials/data/documentation/swiftui/list/init%28selection:content:%29.json) | 将 `https://developer.apple.com/tutorials/data/documentation/`、原始 `topic` 和 `.json` 拼接。用 `sha256` 比对响应字节。阅读页面使用 `https://developer.apple.com/documentation/` 加相同主题。响应变化后重新比对。日期表示核对时间，已安装的 SDK 版本需另行确认。 |
| 2 · `ownerRow` · `indexRow` | 各表从表头第 1 行开始计数。按相同模块查[所属类型](ios-owner-evidence.md)和[导航](ios-visual-index.md)。`swiftIndex` 和 `occIndex` 保留导航种类。`memberEntry` 取自成员的 iOS 平台行。`listed` 没有引入版本，`other` 只有其他平台，`no-platforms` 无平台列表。短横线表示字段缺失或引用不适用。 |
| 3 · `firstForm` · `forms` | 在相同模块的声明表中按起始行和数量读取。`base` 使用主分区。`patch1` 先将首个语言覆盖应用到平台元数据和主分区，再读取声明。分区、声明、参数和标记位置从 1 开始。`selector` 记录标识符标记，`outerKeywords` 为选取的关键字，`names` 为去重的类型标识符。约束、顺序、嵌套和可选性需回到原声明确认。 |
| 4 · `firstArgument` · `arguments` | 读取与声明同模块的参数表。`formRow` 指回声明行。Swift 取 `externalParam` 及仅有内部名称的 `subscript(_:)` 位置。Objective-C 取 `internalParam`。将嵌套回调与选择子参数分开。`inParameterList` 比对显示名称和参数说明标题。语言或文档命名可能造成差异。 |
| 5 · `notes.tsv` | 在基础响应中搜索编号 0 的英文摘要和从 1 开始的正文分区。查找默认值或初始值、边界词、缺失、条件与单位，再回到原文确认。计数有重叠，提及的也可能是其他属性。未检索到不能推出默认值或无限制范围。 |

在带有文字线索的 3,948 个主题中，1,448 个涉及默认值，626 个涉及边界，1,015 个涉及缺失或零，2,305 个涉及条件，750 个涉及单位。例如 [`CALayer.mask`](https://developer.apple.com/documentation/quartzcore/calayer/mask) 在第 2 分区说明默认值 `nil` 与图层关系要求。该属性声明没有参数赋值。参见[透明度与归属关系场景](ios-member-scenarios.md#im16)。

保留[先前未决问题](ios-owner-evidence.md)。手势速度的更新说明仍无法补足 `IS22` 缺少的个别响应。此次查询不改变[支持矩阵](support-matrix.md)、实现顺序或[发布条件](roadmap.md#release-gate)。
