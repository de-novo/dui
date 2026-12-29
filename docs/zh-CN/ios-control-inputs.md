[English](../en/ios-control-inputs.md) | 简体中文 | [한국어](../ko/ios-control-inputs.md)

# iOS · 从控件实参到可见结果

[控件](ios-controls.md) · [122 个试验](../evidence/ios/control-inputs/trials.tsv) · [实参查询](../evidence/ios/control-inputs/keys.tsv) · [Apple 线索](../evidence/ios/control-inputs/leads.tsv) · [Apple 响应](../evidence/ios/control-inputs/apple.tsv) · [dui 来源](../evidence/ios/control-inputs/dui.tsv) · [声明比对](ios-member-inputs.md)

**隐藏滑块标签后检查 `IC044`。** [Apple](https://developer.apple.com/documentation/swiftui/slider/init%28value:in:step:label:oneditingchanged:%29) 仍将其用于辅助功能。[控件绑定](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/rules/controls/bindings.v1.json#L2043)明确忽略 `label`。沿辅助功能路径跟踪原名后再判定是否保留。即使像素相同也要检查朗读名称和调节操作。

## 验证界面前先读一行

[`3d7259571`](https://github.com/de-novo/dui/tree/3d72595715457a6501f95c87743de2152b3d06e6) 的[绑定表](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/rules/controls/bindings.v1.json#L1921-L2247)有 54 个 SwiftUI 名称和 68 个 UIKit 名称。[按 `id` 关联](../evidence/ios/control-inputs/controls.tsv)。从 `surface` 找到具体组件、工厂或表单调用。`owners` 记录所属类型和文档中的父类链。3 个提醒按钮名、3 个嵌套格式类型以及合成的 [`Sheet`](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/rules/input/content.v1.json#L911) 各有单独来源。12 个绑定的所选界面带弃用信息。核对部署目标与实际符号。

| 步骤 | 核对内容 |
| --- | --- |
| [`like`](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/crates/dui-native-map/src/content/names.rs#L63-L112) | 122 个名称与 24 个共享键形成 2,928 对。加入 48 个类条目及 5 个按钮别名继承的 15 个条目。合并同一控件的 6 个重叠项后有 2,985 个候选对。共享键本身无法证明 SDK 提供该实参。 |
| [`early`](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/crates/dui-native-map/src/content/arguments.rs#L244-L280) | 精确内容表与 32 对相交。16 对有类规则，4 对是显式空规则，12 对可规范化输入。进入控件读取前检查条件、改名、展开和剩余实参。`systemImage` 等通用规范化也可能介入。 |
| [`binding` · `read`](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/crates/dui-native-map/src/content/bindings.rs#L122-L190) | 类规则和继承规则优先于共享规则。`choose` 可改变种类，`value` 处理其他输入，`ignore` 消费显式空规则。缺键可能触发 11 个控件的 `absent`。此阶段输入值为空仍算键存在。 |
| [`fallback`](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/crates/dui-native-map/src/content/bindings.rs#L238-L410) | 加入绑定对以外按控件区分的 1,332 项，共 4,317 行。包括精确类型键、通用输入、[注入值](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/rules/input/content.v1.json#L730-L731)和起始种类。`consume` 和 `skip` 表示类处理，`rename` 仅表示规范化，`later` 表示后续候选。按实际结果种类重查剩余键。这是静态查询，调用轨迹需另行记录。 |

[1,584 条链接](../evidence/ios/control-inputs/leads.tsv)覆盖 952 对和 556 条目标路径。449 个绑定对和另外 503 对的名称出现在初始化标签、成员标题、继承成员、配置成员、调用标签或[视图修饰符](ios-visual-index.md)中。这些是区分大小写的检索线索。无标签位置可能有多种含义。3,365 对没有链接不代表 UI 缺失，其中 2,530 对属于共享名称。区分不支持的类型、无关输入与未解析的转换。

## 默认值影响比较的案例

固定项目版本、设备特征和内容。比较省略、显式默认、边界、允许的重置及移除。仅在接受空值或陌生值的边界上测试它们。不要凭截图推断初始值。

| 试验 | 声明与反例 | 比较的观测结果 |
| --- | --- | --- |
| `IC007` · `IC029` | [菜单](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/rules/controls/bindings.v1.json#L1986)借用 3 条按钮规则。[前置条件](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/rules/input/content.v1.json#L600)在 `borderlessButton` 时可隐藏 `buttonStyle`。先只移除菜单样式，再移除按钮样式。 | 保留实际参数集、结果种类、边框、指示器、打开操作及关闭后的焦点。在 5 个别名上分别确认 `role`。 |
| `IC038` · `IC089` | [SwiftUI](https://developer.apple.com/documentation/swiftui/progressview/init%28value:total:%29) 允许 `nil` 表示不确定进度，总量默认为 1，数字限制在 0 到总量之间。[UIKit](https://developer.apple.com/documentation/uikit/uiprogressview/progress) 从 0 开始并限制在 0…1。 | [绑定](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/rules/controls/bindings.v1.json#L2029-L2038)可能先根据 `value` 改变种类，再检查数字。对照到达读取阶段的缺失、空值与数字。检查未解析键、最终种类和朗读进度。 |
| `IC044` · `IC099` | [SwiftUI 连续形式](https://developer.apple.com/documentation/swiftui/slider/init%28value:in:oneditingchanged:%29)默认范围 0…1。[分步形式](https://developer.apple.com/documentation/swiftui/slider/init%28value:in:step:label:oneditingchanged:%29)要求范围，默认步长为 1。 | [UIKit](https://developer.apple.com/documentation/uikit/uislider/value) 初始为 0，边界是 [0](https://developer.apple.com/documentation/uikit/uislider/minimumvalue) 和 [1](https://developer.apple.com/documentation/uikit/uislider/maximumvalue)。越过两端，核对限制及滑块方向。关闭默认启用的[连续更新](https://developer.apple.com/documentation/uikit/uislider/iscontinuous)，比较移动和松手。 |
| `IC061` | [Swift](https://developer.apple.com/documentation/uikit/uibutton/configuration-5rlyb) 与 [Objective-C](https://developer.apple.com/documentation/uikit/uibutton/configuration-7gz60) 各有配置路径。`configurationStyle` 来自 [12 条工厂规则](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/rules/input/content.v1.json#L641-L656)。[8 个形式](../evidence/ios/control-inputs/factories.tsv)标注 15.0，4 个标注 26.0。 | 比较无配置、显式朴素配置和填充状态后的移除。[缺键](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/rules/controls/bindings.v1.json#L2064-L2074)可选择 `plain-button` 和 `custom`。分别核对实际尺寸、圆角、标题和高亮。 |
| `IC068` | SDK 偏好默认为[自动](https://developer.apple.com/documentation/uikit/uidatepicker/preferreddatepickerstyle)。[绑定](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/rules/controls/bindings.v1.json#L2092-L2096)对省略和自动均采用 `compact`。固定时区、区域和[创建日期](https://developer.apple.com/documentation/uikit/uidatepicker/date)。 | [分钟间隔](https://developer.apple.com/documentation/uikit/uidatepicker/minuteinterval)在 1…30 内且必须整除 60。对照 5 和会回退到 1 的 7。[反转边界](https://developer.apple.com/documentation/uikit/uidatepicker/minimumdate)和倒计时模式会忽略日期限制。读取实际模式、显示组件和值。 |
| `IC082` | [数量](https://developer.apple.com/documentation/uikit/uipagecontrol/numberofpages)与[索引](https://developer.apple.com/documentation/uikit/uipagecontrol/currentpage)默认 0。在 3 页时测试 −1、0、2 和 3。减少到 1 再到 0。 | 在正数页时检查限制。[单页隐藏](https://developer.apple.com/documentation/uikit/uipagecontrol/hidesforsinglepage)默认关闭。空集合单独检查，不套用索引公式。 |
| `IC086` | [允许方向](https://developer.apple.com/documentation/uikit/uipopoverpresentationcontroller/permittedarrowdirections)默认任意。[实际方向](https://developer.apple.com/documentation/uikit/uipopoverpresentationcontroller/arrowdirection)在呈现前后未知。把锚点移至不同边缘。 | 在可见时比较箭头与主体。方向缺失时 `below` 只是绑定回退值。主体位于锚点上方时箭头可朝下。 |
| `IC097` | 初始[选择](https://developer.apple.com/documentation/uikit/uisegmentedcontrol/selectedsegmentindex)为空。用 −1 清除。[瞬时模式](https://developer.apple.com/documentation/uikit/uisegmentedcontrol/ismomentary)默认关闭。单独测试禁用分段。 | 区分触摸高亮、松开后选择与值事件。瞬时模式下不从按压推断持久选择。使用长文本改变[宽度分配](https://developer.apple.com/documentation/uikit/uisegmentedcontrol/apportionssegmentwidthsbycontent)。 |
| `IC043` · `IC098` | 对照[表单合成](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/rules/input/content.v1.json#L911)和 UIKit [停靠高度](https://developer.apple.com/documentation/uikit/uisheetpresentationcontroller/detents)。先只给大高度。按从低到高给非空列表。将[选择](https://developer.apple.com/documentation/uikit/uisheetpresentationcontroller/selecteddetentidentifier)设为 `nil`。 | UIKit 从所给最小高度开始。[抓取条可见性](https://developer.apple.com/documentation/uikit/uisheetpresentationcontroller/prefersgrabbervisible)默认关闭。在紧凑高度或上层另有表单时比较请求与可见状态。 |
| `IC102` | [值](https://developer.apple.com/documentation/uikit/uistepper/value)初始为 0，[最小](https://developer.apple.com/documentation/uikit/uistepper/minimumvalue)为 0，[最大](https://developer.apple.com/documentation/uikit/uistepper/maximumvalue)为 100，[步长](https://developer.apple.com/documentation/uikit/uistepper/stepvalue)为 1。最小须小于最大，步长须为正。非法设置可引发异常。 | 对照赋值限制和默认关闭的[循环](https://developer.apple.com/documentation/uikit/uistepper/wraps)。长按再松开，分别切换[重复](https://developer.apple.com/documentation/uikit/uistepper/autorepeat)和[连续事件](https://developer.apple.com/documentation/uikit/uistepper/iscontinuous)。两者默认开启。 |
| `IC104` | 新控件为[启用](https://developer.apple.com/documentation/uikit/uicontrol/isenabled)、[未选](https://developer.apple.com/documentation/uikit/uicontrol/isselected)、[无高亮](https://developer.apple.com/documentation/uikit/uicontrol/ishighlighted)。显式关闭开关后比较[用户点按](https://developer.apple.com/documentation/uikit/uiswitch)与[设置方法](https://developer.apple.com/documentation/uikit/uiswitch/seton%28_:animated:%29)。 | 设置方法可移动滑钮而不发送操作消息。区分 `checked`、`selected`、`pressed` 与 `disabled`。禁用后点按并再次检查。 |
| `IC112` | 初始[文本](https://developer.apple.com/documentation/uikit/uitextfield/text)与[占位符](https://developer.apple.com/documentation/uikit/uitextfield/placeholder)为 `nil`，[边框](https://developer.apple.com/documentation/uikit/uitextfield/borderstyle-swift.property)为无，[清除按钮](https://developer.apple.com/documentation/uikit/uitextfield/clearbuttonmode)从不显示。聚焦后输入再清除模拟字符串。 | 交叉检查空与非空内容、编辑与静止状态。比较文字范围、插入点、清除目标、辅助名称和失焦后占位符的恢复。 |

## 名称不匹配时

[23 条操作与状态链接](../evidence/ios/control-inputs/actions.tsv)覆盖所选键均未匹配的 7 个控件。对 `IC067`、`IC073` 和 `IC079`，用相同选区比较上下文、编辑和旧版菜单。改变委托响应，记录锚点、可用项与关闭后的焦点。对 `IC087` 和 `IC088` 区分打印预览与选择打印机，提交前停止。对 `IC117` 和 `IC118` 比较放大镜移动与失效及选择手柄更新。

[255 份响应](../evidence/ios/control-inputs/apple.tsv)标明所属类型、父类与选定的检查项。根据其分区引用与标签、实际工厂和表单签名以及[导航索引](ios-visual-index.md)中的 Swift 修饰符名称复现 `leads`。匹配实参拼写，从方法名中去掉泛型参数。跳过继承初始化器。按钮和粘贴控件还要查看配置成员。一份锚点响应可链接多个目标。`-` 表示字段缺值。

每个[试验](../evidence/ios/control-inputs/trials.tsv)保留初始帧、首次操作、结果状态与全新复位。从同一起点重复反例。分别改变外观、大字号和阅读方向。辅助功能、几何、资源、回调和时间证据均保留来源标识。区分[构建与宿主](ios-host.md)、[模型转换](mobile-model.md)、两个渲染器及原始应用。未构建或运行应用。所有试验均为 `unverified`。
