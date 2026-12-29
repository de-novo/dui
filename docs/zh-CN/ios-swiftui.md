[English](../en/ios-swiftui.md) | 简体中文 | [한국어](../ko/ios-swiftui.md)

# SwiftUI 界面验证用例

[iOS UI](ios-ui.md) · [Apple 对照表](ios-apple.md) · [模型输入](ios-inputs.md) · [用例来源](../evidence/ios/apple/cases.tsv)

从记录的窗口及数据快照开始各分支，每次只改一个条件。保留修饰顺序及每个边界收到的值。中列区分文档条件与试验输入。末列为测试计划。全部对照均未验证。发现阶段见 [IS01 和 IS02](ios-ui.md)。

## 状态和下一操作

| 用例与 API | 输入及文档条件 | 独立对照 |
| --- | --- | --- |
| <a id="is03"></a>`IS03` [`State`](https://developer.apple.com/documentation/swiftui/state) · [`Binding`](https://developer.apple.com/documentation/swiftui/binding) · [`init(isOn:label:)`](https://developer.apple.com/documentation/swiftui/toggle/init%28ison:label:%29) | 传入 `false` 后点击，让持有方拒绝一次写入。分别以原标识和新标识重试。 | 对照拟写入值、存储值、滑块、无障碍值及回调顺序。重建可能沿用状态。 |
| <a id="is04"></a>`IS04` [`disabled(_:)`](https://developer.apple.com/documentation/swiftui/view/disabled%28_:%29) · [`isEnabled`](https://developer.apple.com/documentation/swiftui/environmentvalues/isenabled) | 测试父子布尔值的 4 种组合。外层禁用可覆盖内层启用。 | 记录实际 `isEnabled`、外观、激活和变更次数。重新启用后重复同一点击。 |
| <a id="is05"></a>`IS05` [`init(value:in:onEditingChanged:)`](https://developer.apple.com/documentation/swiftui/slider/init%28value:in:oneditingchanged:%29) · [`init(value:in:step:onEditingChanged:)`](https://developer.apple.com/documentation/swiftui/slider/init%28value:in:step:oneditingchanged:%29) | 连续形式默认范围为 `0...1`。此处的分步形式要求范围，默认步长为 1。测试 `0...4` 和步长 2。 | 拖到两端、中点及步进边界两侧。区分编辑阶段、绑定写入与无障碍递增。 |
| <a id="is06"></a>`IS06` [`init(value:total:)`](https://developer.apple.com/documentation/swiftui/progressview/init%28value:total:%29) | 默认总量是 1。无值时进度不确定。总量为 1 时测试 `nil`、−1、0、0.5、1 和 2。 | 比较确定进度的边界限制与固定时刻的动态指示器。保留原始越界值。 |
| <a id="is07"></a>`IS07` [`FocusState`](https://developer.apple.com/documentation/swiftui/focusstate) · [`focused(_:equals:)`](https://developer.apple.com/documentation/swiftui/view/focused%28_:equals:%29) · [`submitLabel(_:)`](https://developer.apple.com/documentation/swiftui/view/submitlabel%28_:%29) | 从首个输入框移到下一框，提交、清除焦点并禁用输入框。 | 核对焦点标识、占位、选择、校验文案及下一操作。在手机上检查键盘边距。 |
| <a id="is08"></a>`IS08` [`sheet(isPresented:onDismiss:content:)`](https://developer.apple.com/documentation/swiftui/view/sheet%28ispresented:ondismiss:content:%29) · [`allowsHitTesting(_:)`](https://developer.apple.com/documentation/swiftui/view/allowshittesting%28_:%29) | 打开面板，尝试被遮挡操作，取消半途关闭后再彻底关闭。另行切换覆盖层的命中测试。 | 检查最前目标及焦点恢复。区分呈现绑定、命中参与及无障碍暴露。 |

## 布局、文字与资源

| 用例与 API | 输入及文档条件 | 独立对照 |
| --- | --- | --- |
| <a id="is09"></a>`IS09` [`frame(width:height:alignment:)`](https://developer.apple.com/documentation/swiftui/view/frame%28width:height:alignment:%29) · [`padding(_:_:)`](https://developer.apple.com/documentation/swiftui/view/padding%28_:_:%29) | 框尺寸默认为 `nil`，对齐默认为 `center`。内边距默认所有边，数值由平台决定。测试省略、0、8 pt。 | 交换内边距与固定框的顺序。对比方向翻转前后的提议尺寸、子项响应、外部边界和背景。 |
| <a id="is10"></a>`IS10` [`layoutPriority(_:)`](https://developer.apple.com/documentation/swiftui/view/layoutpriority%28_:%29) · [`ViewThatFits`](https://developer.apple.com/documentation/swiftui/viewthatfits) | 给两个长文本同级项设常用优先级 0，将一项调为 1，逐步缩窄直到候选变化。 | 记录阈值两侧选中子项、基线和截断。未显示的替代项仍是候选。 |
| <a id="is11"></a>`IS11` [`lineLimit(_:)`](https://developer.apple.com/documentation/swiftui/view/linelimit%28_:%29-513mb) · [`lineLimit(_:)`](https://developer.apple.com/documentation/swiftui/view/linelimit%28_:%29) · [`lineLimit(_:reservesSpace:)`](https://developer.apple.com/documentation/swiftui/view/linelimit%28_:reservesspace:%29) | 比较 `nil`、1、`2...4` 以及上限 2 时是否预留空间。区分可选整数与范围重载。 | 测量短文本和溢出文本。比较 `Text` 截断与纵向 `TextField` 内滚动以及行高。 |
| <a id="is12"></a>`IS12` [`dynamicTypeSize(_:)`](https://developer.apple.com/documentation/swiftui/view/dynamictypesize%28_:%29-26aj0) · [`minimumScaleFactor(_:)`](https://developer.apple.com/documentation/swiftui/view/minimumscalefactor%28_:%29) | 从 `large` 切换到 `accessibility3`，再将一个子树的上限设为 `xxxLarge`。在文档区间内尝试缩放因子 0、0.5、1。 | 核对生效类别、字形度量、基线和末个可见字形。保留缩放前的字符串和无障碍名称。 |
| <a id="is13"></a>`IS13` [`opacity(_:)`](https://developer.apple.com/documentation/swiftui/view/opacity%28_:%29) · [`preferredColorScheme(_:)`](https://developer.apple.com/documentation/swiftui/view/preferredcolorscheme%28_:%29) | 不透明度从 0 到 1。在同一视图应用两次 0.5，再把外层修饰移至重叠子项的组。单独切换浅色到深色。 | 首个试验检查乘积 0.25。独立取样重叠处及外部像素，按呈现层记录实际外观。 |
| <a id="is14"></a>`IS14` [`resizable(capInsets:resizingMode:)`](https://developer.apple.com/documentation/swiftui/image/resizable%28capinsets:resizingmode:%29) · [`AsyncImagePhase`](https://developer.apple.com/documentation/swiftui/asyncimagephase) | 默认端盖边距为空，模式为 `stretch`。比较平铺与拉伸边框，离线提供空、成功和失败阶段。 | 固定图像摘要、比例、着色、裁切及占位边界。改选图像后拒绝旧请求的完成结果。 |
| <a id="is15"></a>`IS15` [`ForEach`](https://developer.apple.com/documentation/swiftui/foreach) · [`scrollPosition(id:anchor:)`](https://developer.apple.com/documentation/swiftui/view/scrollposition%28id:anchor:%29) · [`init(_:showsIndicators:content:)`](https://developer.apple.com/documentation/swiftui/scrollview/init%28_:showsindicators:content:%29) | 此初始化默认纵向且显示指示器。滚动到稳定标识项，在前面插入、重排，再删除该项。 | 记录可见行、实际生成行、偏移、锚点与焦点项。不推定未布局行的几何。 |

## 无障碍与更新

| 用例与 API | 输入及文档条件 | 独立对照 |
| --- | --- | --- |
| <a id="is16"></a>`IS16` [`accessibilityElement(children:)`](https://developer.apple.com/documentation/swiftui/view/accessibilityelement%28children:%29) · [`accessibilityLabel(_:)`](https://developer.apple.com/documentation/swiftui/view/accessibilitylabel%28_:%29) · [`accessibilityValue(_:)`](https://developer.apple.com/documentation/swiftui/view/accessibilityvalue%28_:%29) | 此分组默认 `ignore`。在含标签、值和两个操作的行上对照 `combine` 与 `contain`。 | 记录焦点停靠点、读出的标签和值、特征及操作接收者。截图一致仍需核验。 |
| <a id="is17"></a>`IS17` [`animation(_:value:)`](https://developer.apple.com/documentation/swiftui/view/animation%28_:value:%29) · [`disablesAnimations`](https://developer.apple.com/documentation/swiftui/transaction/disablesanimations) · [`accessibilityReduceMotion`](https://developer.apple.com/documentation/swiftui/environmentvalues/accessibilityreducemotion) | 改变一个跟踪值，中途打断并反向。分别在减弱动态效果和事务覆盖下重试。 | 对照请求状态、采样时可见位置及最终焦点。即使动画保留也记录实际策略。 |

## iOS 27 新分支

| 用例与 API | 输入及文档条件 | 独立对照 |
| --- | --- | --- |
| <a id="is18"></a>`IS18` [`splitArrangementLayoutRatio(_:)`](https://developer.apple.com/documentation/swiftui/view/splitarrangementlayoutratio%28_:%29) · [`contentMargins(for:edges:alignment:)`](https://developer.apple.com/documentation/swiftui/view/contentmargins%28for:edges:alignment:%29) | 在非对称边距和尺寸变化下尝试偏好比例 0、0.5、1。 | 记录选定布局、实际分隔线及内容边界。仅凭偏好无法确定最终分割。 |
| <a id="is19"></a>`IS19` [`toolbarVerticalBehavior(_:)`](https://developer.apple.com/documentation/swiftui/view/toolbarverticalbehavior%28_:%29) · [`textInputBorderShape(_:)`](https://developer.apple.com/documentation/swiftui/view/textinputbordershape%28_:%29) | 比较系统布局与停用竖栏。另行改变聚焦及未聚焦输入框的边框。 | 核对可见和溢出操作、内容宽度、焦点环及圆角遮罩。标记缺失的设备条件。 |
| <a id="is20"></a>`IS20` [`scrollGestureAxisLock(_:)`](https://developer.apple.com/documentation/swiftui/view/scrollgestureaxislock%28_:%29) · [`swipeActionsContainer()`](https://developer.apple.com/documentation/swiftui/view/swipeactionscontainer%28%29) | 在带侧滑操作的行上斜向滚动。分别测试主轴切换、取消和释放。 | 检查滚动偏移、露出的按钮及事件接收者。显示操作不代表已执行。 |
| <a id="is21"></a>`IS21` [`photosPicker(isPresented:selection:selectionRange:selectionBehavior:matching:preferredItemEncoding:)`](https://developer.apple.com/documentation/swiftui/view/photospicker%28ispresented:selection:selectionrange:selectionbehavior:matching:preferreditemencoding:%29) · [`fileExporter(isPresented:document:contentType:defaultFilename:onCompletion:onCancellation:)`](https://developer.apple.com/documentation/swiftui/view/fileexporter%28ispresented:document:contenttype:defaultfilename:oncompletion:oncancellation:%29) | 在 iOS 27.3 打开本地样例选择器。在下限处取消，再选到配置上限。另行测试导出取消。 | 记录实际呈现、返回选择、取消和返回焦点。使用一次性样例内容。外部系统界面在观测前保持未验证。 |

## 间接声明核查

| 用例与 API | 输入及文档条件 | 独立对照 |
| --- | --- | --- |
| <a id="is22"></a>`IS22` [`MagnifyGesture`](https://developer.apple.com/documentation/swiftui/magnifygesture) · [`RotateGesture`](https://developer.apple.com/documentation/swiftui/rotategesture) | 分别改变缩放及角度，以不同速度取消或结束。固定手势原点与坐标。 | 比较报告值、保留变换、裁切及最终命中区域。用项目 SDK 确认嵌套值字段。 |
| <a id="is23"></a>`IS23` [`path(in:)`](https://developer.apple.com/documentation/swiftui/shape/path%28in:%29) · [`layoutDirectionBehavior`](https://developer.apple.com/documentation/swiftui/shape/layoutdirectionbehavior) · [`corners(in:)`](https://developer.apple.com/documentation/swiftui/roundedrectangularshape/corners%28in:%29) | 分别在正方形及矩形边界使用非对称形状。反转布局方向，独立改变圆角半径。 | 获取各具体类型的实际路径。比较轮廓、裁切和命中区域。协议标题无法提供路径数据。 |
| <a id="is24"></a>`IS24` [`scale(by:)`](https://developer.apple.com/documentation/swiftui/vectorarithmetic/scale%28by:%29) | 比较可见过渡的起点、中点及中断。区分动画向量与尺寸变换。 | 只在可见值改变时检查这项计算。单独记录插值状态和时刻。 |
| <a id="is25"></a>`IS25` [`spacing(subviews:cache:)`](https://developer.apple.com/documentation/swiftui/layout/spacing%28subviews:cache:%29) | 用相同子项对照网格和类型擦除布局。改变一个子项后从新布局重试。 | 区分返回父级的间距偏好和最终间距及框。检查编辑后缓存是否失效。 |
| <a id="is26"></a>`IS26` [`intersection(_:)`](https://developer.apple.com/documentation/swift/setalgebra/intersection%28_:%29) · [`symmetricDifference(_:)`](https://developer.apple.com/documentation/swift/setalgebra/symmetricdifference%28_:%29) · [`union(_:)`](https://developer.apple.com/documentation/swift/setalgebra/union%28_:%29) | 只有列选项影响界面时才改变允许的表格自定义操作集合。 | 核对显示的菜单、可见列和保存顺序。排除通用集合运算。 |
