[English](../en/ios-member-inputs.md) | 简体中文 | [한국어](../ko/ios-member-inputs.md)

# iOS · 比对项目参数与 DUI 规则

[iOS 屏幕](ios-ui.md) · [所属类型核对](ios-owner-evidence.md) · [成员依据](ios-screen-members.md) · [29 个场景](ios-member-scenarios.md) · [宿主](ios-host.md)

**名称匹配仍可能丢失可见选项。** `IC008` 的声明默认允许调整不透明度。类处理计划消耗此键而不安排操作。除所选颜色外，还要比对可用操作。以下结论限于[固定修订](../evidence/ios/members/dui.tsv)中的静态输入。运行时效果尚未验证。

## 追踪单个输入

[`swiftui.tsv`](../evidence/ios/members/swiftui.tsv) · [`swiftui-forms.tsv`](../evidence/ios/members/swiftui-forms.tsv) · [`swiftui-arguments.tsv`](../evidence/ios/members/swiftui-arguments.tsv) · [`controls.tsv`](../evidence/ios/members/controls.tsv) · [`control-forms.tsv`](../evidence/ios/members/control-forms.tsv)

1. 打开 [`ColorPicker`](https://developer.apple.com/documentation/swiftui/colorpicker/init%28_:selection:supportsopacity:%29) 的 `IMS0424`。SwiftUI 主题第 425 行指向声明第 425 行和参数第 258–260 行。第 3 个参数是 `supportsOpacity`，位于标记 19。显示的默认值为 `true`。记录所选重载的准确标题类型与绑定类型。

2. 从[线索](../evidence/ios/control-inputs/leads.tsv)第 120 行找到[键](../evidence/ios/control-inputs/keys.tsv)第 280 行。规则 [`content.v1.json#L592`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/rules/input/content.v1.json#L592) 中此键为 `null`。处理计划 [`arguments.rs#L74`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/crates/dui-native-map/src/content/arguments.rs#L74-L94) 从剩余项移除给定名称。空规则不安排类操作。区分规则中的空值、省略参数、显式传入假值与输入数据中的显式空值。

3. 单独检查键第 279 行的 `selection`。规则把颜色传给 `accentColor`。仅凭此无法确定可见的透明度控件或取消后的绑定。用 [IM07](ios-member-scenarios.md#im07) 追踪下一操作。

| 关联场景 | 已核实依据 | 首个未决步骤 |
| --- | --- | --- |
| [`IC006` · `IMS0232`](ios-member-scenarios.md#im18) · [`content.v1.json#L616`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/rules/input/content.v1.json#L616) | 初始化方法第 155–156 行包含 `request` 和 `scale`。类规则写有 `url` 并把 `scale` 限于 1。先前键表中该控件没有 `request` 行。 | 分别追踪解析后的请求及比例 2。在将图像差异归入绘制之前，检查成员测试 [`mod.rs#L233`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/crates/dui-native-map/src/content/widgets/values/mod.rs#L233-L239) 和失败信号 [`mod.rs#L190`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/crates/dui-native-map/src/content/widgets/values/mod.rs#L190-L203)。 |
| [`IC013` · `IMS0602`](ios-member-scenarios.md#im24) · [`content.v1.json#L594`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/rules/input/content.v1.json#L594) | 参数第 453 行记录集合默认值。声明提供日期与时间分量。键第 434 行将参数重命名为 `mode`。 | 追踪规范化键、所选日期和实际日历。比对切换区域后哪些字段可编辑。 |
| [`IC028` · `IMS1570`](ios-member-scenarios.md#im08) | 键第 938 行把 `selection` 留给后续步骤。只看组声明会遗漏 iOS 的两种选择方式。 | 比对复用行前核实可选性、选中身份和编辑状态。未观测到选择事件时，记录路径缺口。 |
| [`IC061` · `IMU1581`](ios-member-scenarios.md#im27) | UIKit 配置属性位于线索第 1,246 行和键第 2,163 行。另一个构造方法还可能复制操作图像。 | 更新状态后核实实际图像槽、指示器位置和可用操作。仅有加载指示器无法确定按钮已禁用。 |

## 双向核对

[`controls.tsv`](../evidence/ios/members/controls.tsv) · [`control-forms.tsv`](../evidence/ios/members/control-forms.tsv) · [`initializers.tsv`](../evidence/ios/members/initializers.tsv) · [`initializer-keys.tsv`](../evidence/ios/members/initializer-keys.tsv)

[原有 1,584 条线索](../evidence/ios/control-inputs/leads.tsv)中有 669 条关联此次 302 个独立主题，涉及 70 个控件和 256 个控件与参数组合。其余 915 条属于其他路径。区分 554 个初始化标签、96 个直接成员、12 个继承名称和 7 个配置名称。同一组合可能有多条候选声明。

663 条线索的主声明和元数据都包含 iOS。其余 6 条通过关联声明找到 iOS，均属于 `IC028`。1,023 条匹配关联中，309 条重复了组代表。项目选定重载之前，名称匹配仅是线索。值的解析和转换成功仍需单独核实。

| 查找 | 解读 |
| --- | --- |
| `controls.tsv` | 在原[控件表](ios-control-inputs.md)查找 `leadRow`、`trialRow` 和 `keyRow`。区分大小写匹配 Swift 标签或标识符。沿 `table`、`formRow` 和 `argumentRow` 找到声明与参数。原来的 `read` 分类描述静态规则阶段。 |
| `control-forms.tsv` | 从 `firstLinked` 起读取 `linked` 行。`target` 指向[关联声明](../evidence/ios/members/target-forms.tsv)和[关联参数](../evidence/ios/members/target-arguments.tsv)。`same-group` 表示匹配的代表声明。保留来源，不增加界面场景。仅当两个平台字段均含 iOS 时计为关联的 iOS 记录。 |
| `initializers.tsv` | 反向查找时，从与[控件路径](../evidence/ios/control-inputs/controls.tsv)准确匹配的父项下的直接 Swift `init(` 路径开始。纳入关联声明和无参数初始化方法。已在主集合中的路径保留在原处。此项比对排除继承方法、工厂、修饰符与 Objective-C 选择子。 |
| `initializer-keys.tsv` | 从 `firstMatch` 起按参数数量读取。将各标签与原[键表](../evidence/ios/control-inputs/keys.tsv)比对。`unlisted` 表示原表没有准确组合。判断模型是否缺少输入之前，核实调用点、位置含义、规范化和最终控件种类。 |

69 个控件包含 266 条主声明和 364 条额外声明，后者中 109 条匹配代表声明。630 条声明中 10 条无参数。2,014 个参数位置中 1,592 个匹配已有键。其中 18 个的组合在其他声明中已知，但原有线索未包含当前路径。其余 422 个位置对应 39 个控件、45 个标签上的 [76 个未列组合](../evidence/ios/members/unlisted.tsv)。422 个位置含代表声明中重复的 73 个位置，使用组合表避免重复计数。

## 先核实哪些未列名称

从 [76 个组合](../evidence/ios/members/unlisted.tsv)的 `matchRows` 打开 `initializer-keys.tsv` 对应行。全部 76 个组合均至少有一条两处标明 iOS 的声明。以下分类建议每个组合的首项检查。关联示例仅说明测试方法，实际接收者需在选中控件上确认。

| 检查 | 组合 | 继续条件 |
| --- | --- | --- |
| `entry` | 29 | 对于 `coder`、`nibName` 和 `bundle`，仅在选择不同内容或阻塞实际窗口时追踪构造过程。 |
| `handoff` | 18 | 对文档和粘贴操作，比对提供类型、可见系统选项、取消与返回。不记录外部数据。 |
| `collection` | 8 | 插入后比对项目身份、子项、行内容和复用。区分顺序变化与选择变化。 |
| `appearance` · `edit` | 5 · 5 | 固定宽度，改变格式或文字布局。编辑时对比提交前后的选择、增减回调和朗读值。 |
| `navigation` · `content` | 4 · 3 | 打开再返回后比对实际目标和层次。`IC020` 中的 `_` 可能代表 `title` 或 `actions`。核实内部名称。 |
| `resource` · `command` | 2 · 2 | 分别解析图像请求与事务。只沿实际交互追踪菜单主要操作和委托调用。 |

## 区分参数的归属

[`uikit-forms.tsv`](../evidence/ios/members/uikit-forms.tsv) · [`uikit-arguments.tsv`](../evidence/ios/members/uikit-arguments.tsv) · [`quartzcore-arguments.tsv`](../evidence/ios/members/quartzcore-arguments.tsv)

**无标签 Swift 参数需核对重载。** `IC038` 和 `IMS1907` 中，标题资源的代表声明标注 16.0。关联的 [`StringProtocol`](https://developer.apple.com/documentation/swiftui/progressview/init%28_:%29-3q5nf)、[`LocalizedStringKey`](https://developer.apple.com/documentation/swiftui/progressview/init%28_:%29-6k5se) 和 [`Progress`](https://developer.apple.com/documentation/swiftui/progressview/init%28_:%29-l5vj) 声明标注 14.0。标签均为 `_`。保持标题显示相同，先只改变区域，再改变进度值。分别记录文字解析、进度比例和朗读值。

**区分回调内部输入和方法参数。** UIKit 声明第 3,805 行的 [`colorWithDynamicProvider:`](https://developer.apple.com/documentation/uikit/uicolor/colorwithdynamicprovider:) 接收标记 12 处的 `dynamicProvider`。提供方接收标记 10 处的 `traitCollection`。参数第 2,683–2,684 行按标记顺序排列。嵌套值可影响最终颜色。解析特征后在浅色和深色下对比相同提供方。

主表含 7,912 个 Swift 标签、53 个仅有内部名称的 Swift 下标位置和 4,020 个 Objective-C 参数位置。`scope` 区分 3,739 个选择子参数、132 个函数参数和 149 个嵌套参数。选择子与类型括号闭合后的外层参数关联。`ordinal` 是包含嵌套位置的标记顺序。方法的实际参数数量需用项目工具链确认。

## 区分省略、缺失和值

| 声明依据 | 主表位置数 | 比对方法 |
| --- | --- | --- |
| `none` | 11,050 | 该位置没有显示赋值。先查属性、调用点和环境，再判断默认值。 |
| `nil` | 299 | 对比省略和显式缺失，再与[图例间距](ios-member-scenarios.md#im29)为 0 等具体值比对。 |
| `name` · `number` · `bool` | 238 · 136 · 124 | 保留写法和单位。对比显式默认值、相邻允许值和恢复。默认值本身无法确定完整取值范围。 |
| `empty-array` · `empty-string` · `empty-map` | 35 · 11 · 6 | 对比空内容、缺少输入和非空值。保留结果操作和无障碍名称。 |
| `range` | 5 | [仪表](https://developer.apple.com/documentation/swiftui/gauge/init%28value:in:label:%29)显示 `0...1`。比对两端、0.5 和显式范围。测试越界值时保留请求的边界。 |
| `call` · `block` · `collection` | 43 · 31 · 7 | 复合表达式需回查原始标记。表中只保留形式。使用实际项目解析回调和计算值。 |

显式赋值共 935 个，按参数标记之间显示的赋值计数。只在正文出现的属性默认值、单位和条件见[说明线索](ios-screen-members.md)。
