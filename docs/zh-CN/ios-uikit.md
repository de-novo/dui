[English](../en/ios-uikit.md) | 简体中文 | [한국어](../ko/ios-uikit.md)

# UIKit 界面验证用例

[iOS UI](ios-ui.md) · [Apple 对照表](ios-apple.md) · [模型输入](ios-inputs.md) · [用例来源](../evidence/ios/apple/cases.tsv)

确认 [IU01](ios-ui.md) 的连接窗口和最前控制器。每项记录初始状态、单一刺激、事件顺序、稳定界面与反例。保留视图、控件部位、坐标空间、比例及外观。所有对照均未验证。

## 控件状态和事件

| 用例与 API | 输入及文档条件 | 独立对照 |
| --- | --- | --- |
| <a id="iu02"></a>`IU02` [`init(frame:)`](https://developer.apple.com/documentation/uikit/uiswitch/init%28frame:%29) · [`isOn`](https://developer.apple.com/documentation/uikit/uiswitch/ison) · [`setOn(_:animated:)`](https://developer.apple.com/documentation/uikit/uiswitch/seton%28_:animated:%29) | 明确从关闭开始。框架初始化忽略指定尺寸。比较点击、`setOn(true, animated: false)` 和重复赋值。 | 测量实际边界、滑块及事件次数。单纯设置值不发送操作消息。分别检查提交值与绘制着色。 |
| <a id="iu03"></a>`IU03` [`isEnabled`](https://developer.apple.com/documentation/uikit/uicontrol/isenabled) · [`valueChanged`](https://developer.apple.com/documentation/uikit/uicontrol/event/valuechanged) · [`sendActions(for:)`](https://developer.apple.com/documentation/uikit/uicontrol/sendactions%28for:%29) | 新控件在未另行配置时默认启用。禁用、点击、启用后再点击。另行测试显式事件分发。 | 验证禁用控件忽略触摸。记录实际目标调用次数和下一可见操作。显式分发不能证明命中。 |
| <a id="iu04"></a>`IU04` [`minimumValue`](https://developer.apple.com/documentation/uikit/uislider/minimumvalue) · [`maximumValue`](https://developer.apple.com/documentation/uikit/uislider/maximumvalue) · [`value`](https://developer.apple.com/documentation/uikit/uislider/value) · [`isContinuous`](https://developer.apple.com/documentation/uikit/uislider/iscontinuous) | 默认值依次为 0、1、0 和 `true`。赋值 −1、0.5、2。把下限调到上限以上，再用新实例反向测试。 | 检查边界钳制及另一端点的调整。比较开启和关闭连续更新时的拖动事件。 |
| <a id="iu05"></a>`IU05` [`minimumValue`](https://developer.apple.com/documentation/uikit/uistepper/minimumvalue) · [`maximumValue`](https://developer.apple.com/documentation/uikit/uistepper/maximumvalue) · [`stepValue`](https://developer.apple.com/documentation/uikit/uistepper/stepvalue) · [`wraps`](https://developer.apple.com/documentation/uikit/uistepper/wraps) | 默认值为 0、100、1、`false`。从 99 起递增两次，开启循环后重试。步长 0 或更小均无效。 | 检查按钮启用状态与结果值。隔离无效配置，预期出现参数异常。 |
| <a id="iu06"></a>`IU06` [`selectedSegmentIndex`](https://developer.apple.com/documentation/uikit/uisegmentedcontrol/selectedsegmentindex) · [`progress`](https://developer.apple.com/documentation/uikit/uiprogressview/progress) | 从 `noSegment` 及进度 0 开始。依次选择不同分段。分别提供低于 0 和高于 1 的进度。 | 核对选择索引、无障碍选择与应用更新。进度值会被限制在闭区间。 |

## 几何及输入目标

| 用例与 API | 输入及文档条件 | 独立对照 |
| --- | --- | --- |
| <a id="iu07"></a>`IU07` [`alpha`](https://developer.apple.com/documentation/uikit/uiview/alpha) · [`hitTest(_:with:)`](https://developer.apple.com/documentation/uikit/uiview/hittest%28_:with:%29) · [`isUserInteractionEnabled`](https://developer.apple.com/documentation/uikit/uiview/isuserinteractionenabled) | 对普通可交互视图测试透明度 0、0.009、0.01、0.5、1。文档排除条件是小于 0.01。基类交互默认 `true`。检查覆盖值。 | 在子项内及父项外取点。等于阈值时还需核对边界和祖先。独立比较绘制。 |
| <a id="iu08"></a>`IU08` [`isHidden`](https://developer.apple.com/documentation/uikit/uiview/ishidden) · [`clipsToBounds`](https://developer.apple.com/documentation/uikit/uiview/clipstobounds) · [`arrangedSubviews`](https://developer.apple.com/documentation/uikit/uistackview/arrangedsubviews) | 基类隐藏和裁切默认为 `false`。放置普通、排列及溢出子项，比较隐藏与裁切而不移除子项。 | 记录层级归属、同级位置及可见区域。单独检查滚动视图子类及无障碍焦点。 |
| <a id="iu09"></a>`IU09` [`isLayoutMarginsRelativeArrangement`](https://developer.apple.com/documentation/uikit/uistackview/islayoutmarginsrelativearrangement) · [`layoutIfNeeded()`](https://developer.apple.com/documentation/uikit/uiview/layoutifneeded%28%29) | 栈相对边距排列默认 `false`。给起始边 16 pt 后启用，再反转方向。 | 比较布局前后排列项的框。清单的空写入列表使其成为优先核查的反例。 |
| <a id="iu10"></a>`IU10` [`priority`](https://developer.apple.com/documentation/uikit/nslayoutconstraint/priority) · [`required`](https://developer.apple.com/documentation/uikit/uilayoutpriority/required) | 优先级大于零且不超过默认的 `required`。在空间不足时比较 750 和 751。在必需与可选间切换时重新创建约束。 | 保存两条约束、优先级及求解框。标记冲突及几何歧义。优先级 0 单独作为无效用例。 |
| <a id="iu11"></a>`IU11` [`frame`](https://developer.apple.com/documentation/uikit/uiview/frame) · [`bounds`](https://developer.apple.com/documentation/uikit/uiview/bounds) · [`convert(_:to:)`](https://developer.apple.com/documentation/uikit/uiview/convert%28_:to:%29-2kf3d) | 改变局部原点并旋转。非单位变换时框未定义。 | 记录边界、中心、变换和转换到同一窗口的角点。区分外接矩形及旋转命中区域。 |
| <a id="iu12"></a>`IU12` [`safeAreaInsets`](https://developer.apple.com/documentation/uikit/uiview/safeareainsets) · [`adjustedContentInset`](https://developer.apple.com/documentation/uikit/uiscrollview/adjustedcontentinset) · [`contentOffset`](https://developer.apple.com/documentation/uikit/uiscrollview/contentoffset) | 连接窗口，滚动后显示栏并改变边距调整策略。键盘显示时重试。 | 记录原始及调整边距、视口、偏移和首个可见行。避免重复加安全区域。键盘遮挡需设备对照。 |

## 文字、资源和语义

| 用例与 API | 输入及文档条件 | 独立对照 |
| --- | --- | --- |
| <a id="iu13"></a>`IU13` [`numberOfLines`](https://developer.apple.com/documentation/uikit/uilabel/numberoflines) · [`adjustsFontSizeToFitWidth`](https://developer.apple.com/documentation/uikit/uilabel/adjustsfontsizetofitwidth) · [`minimumScaleFactor`](https://developer.apple.com/documentation/uikit/uilabel/minimumscalefactor) | 默认行数上限为 1，设为 0 取消上限。自动缩小初始关闭。窄单行下比较缩放下限 0.5 和 1。 | 核对相对原文的基线、末个可见字形和省略号。单独改变宽度及行数。 |
| <a id="iu14"></a>`IU14` [`scaledFont(for:)`](https://developer.apple.com/documentation/uikit/uifontmetrics/scaledfont%28for:%29) · [`adjustsFontForContentSizeCategory`](https://developer.apple.com/documentation/uikit/uicontentsizecategoryadjusting/adjustsfontforcontentsizecategory) | 比较正文首选字体及从原始字号缩放的自定义字体。分别开启和关闭自动更新后提高内容大小类别。 | 核对实际字体、点数、回退、段间距及重排。检查重复缩放。 |
| <a id="iu15"></a>`IU15` [`placeholder`](https://developer.apple.com/documentation/uikit/uitextfield/placeholder) · [`text`](https://developer.apple.com/documentation/uikit/uitextfield/text) · [`attributedText`](https://developer.apple.com/documentation/uikit/uitextfield/attributedtext) | 比较空、编辑、组合、提交和清空状态。占位默认为 `nil`。在富文本后赋普通文本。 | 单独检查范围与属性、光标、组合范围、占位及校验。按设备记录输入法行为。 |
| <a id="iu16"></a>`IU16` [`init(named:in:compatibleWith:)`](https://developer.apple.com/documentation/uikit/uiimage/init%28named:in:compatiblewith:%29) · [`displayScale`](https://developer.apple.com/documentation/uikit/uitraitcollection/displayscale) · [`tintColor`](https://developer.apple.com/documentation/uikit/uiview/tintcolor) | 固定资源名，分别改变外观、显示比例和着色。加入缺失资源及复用单元格。 | 核对选中变体、像素与点尺寸、渲染模式及裁切。拒绝复用后返回的旧图像。 |
| <a id="iu17"></a>`IU17` [`accessibilityLabel`](https://developer.apple.com/documentation/objectivec/nsobject-swift.class/accessibilitylabel) · [`accessibilityValue`](https://developer.apple.com/documentation/objectivec/nsobject-swift.class/accessibilityvalue) · [`accessibilityActivate()`](https://developer.apple.com/documentation/objectivec/nsobject-swift.class/accessibilityactivate%28%29) | 固定显示标签，只改无障碍值。分别执行直接点击和辅助激活。 | 在设备上记录标签、值、特征、焦点顺序、播报和实际激活结果。语义树与视图包含关系分开。 |

## 呈现层及环境

| 用例与 API | 输入及文档条件 | 独立对照 |
| --- | --- | --- |
| <a id="iu18"></a>`IU18` [`topViewController`](https://developer.apple.com/documentation/uikit/uinavigationcontroller/topviewcontroller) · [`visibleViewController`](https://developer.apple.com/documentation/uikit/uinavigationcontroller/visibleviewcontroller) · [`presentedViewController`](https://developer.apple.com/documentation/uikit/uiviewcontroller/presentedviewcontroller) | 在栈上呈现控制器，开始关闭后取消。然后完成关闭。 | 在每个边界核对栈顶、实际可见控制器、键窗口、焦点及可用手势。 |
| <a id="iu19"></a>`IU19` [`model()`](https://developer.apple.com/documentation/quartzcore/calayer/model%28%29) · [`presentation()`](https://developer.apple.com/documentation/quartzcore/calayer/presentation%28%29) · [`isReduceMotionEnabled`](https://developer.apple.com/documentation/uikit/uiaccessibility/isreducemotionenabled) | 在中断的过渡前、中、后取样。改变动态效果偏好后重复。 | 分开保留模型层与呈现层。缺少呈现层时该样本未验证。检查最终焦点和输入接受情况。 |
| <a id="iu20"></a>`IU20` [`reservedRegions(kind:options:)`](https://developer.apple.com/documentation/uikit/uiview/reservedregions%28kind:options:%29) · [`preferredVerticalBarBehavior`](https://developer.apple.com/documentation/uikit/uiviewcontroller/preferredverticalbarbehavior) · [`registerSceneAccessory(_:)`](https://developer.apple.com/documentation/uikit/uiviewcontroller/registersceneaccessory%28_:%29) | 在 iOS 27 兼容窗口分别改变保留区、栏策略及场景附属项。 | 检查窗口变化前后被遮挡内容、按钮位置和命中区域。注明不适用的硬件或系统组合。 |
| <a id="iu21"></a>`IU21` [`isStatusBarHidden`](https://developer.apple.com/documentation/uikit/uiapplication/isstatusbarhidden) · [`prefersStatusBarHidden`](https://developer.apple.com/documentation/uikit/uiviewcontroller/prefersstatusbarhidden) | 分别检查旧键及控制器偏好。应用属性从 iOS 13 起已弃用。 | 更改可见控制器并检查状态栏、实际安全区域和首行。保留索引拼写差异。 |
| <a id="iu22"></a>`IU22` [`init(CIColor:)`](https://developer.apple.com/documentation/uikit/uicolor/init%28cicolor:%29-2b5ik) · [`init(CIColor:)`](https://developer.apple.com/documentation/uikit/uicolor/init%28cicolor:%29-5fqhu) · [`init(ciColor:)`](https://developer.apple.com/documentation/uikit/uicolor/init%28cicolor:%29-2z057) | 将[准确标签及两个合成标识](ios-input-relationships.md)与选定签名和源色彩空间对照。 | 区分输入通道、转换后颜色及最终像素。合并名称前要求编译器标识。 |
| <a id="iu23"></a>`IU23` [`configuration`](https://developer.apple.com/documentation/uikit/uicontentview-5fh3z/configuration) · [`prepareForReuse()`](https://developer.apple.com/documentation/uikit/uitableviewcell/prepareforreuse%28%29) | 替换列表行配置及内容不可用配置。滚动后复用单元格。 | 检查标题、图像、无障碍名称、选择及残留内容。独立核实各具体类型的协议遵循。 |
