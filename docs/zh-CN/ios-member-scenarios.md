[English](../en/ios-member-scenarios.md) | 简体中文 | [한국어](../ko/ios-member-scenarios.md)

# iOS · 成员的屏幕比对场景

[成员依据](ios-screen-members.md) · [23 项检查](ios-visual-index.md) · [29 个场景](../evidence/ios/members/cases.tsv) · [既有场景](../evidence/ios/control-inputs/trials.tsv) · [宿主](ios-host.md)

**从 [IM07](#im07) 开始。** 色样看起来正确时仍可能缺少下一操作。记录初始控件、操作结果和恢复后的画面。所有场景均为 `unverified`。输入值仅用于设计对比，不能作为实测结果或通用取值范围。

固定应用修订、目标 SDK、部署目标、重载、语言、场景、视口、比例、安全区域、数据、区域、字体、外观、无障碍设置和时间。每次变更前恢复相同的初始状态。使用本地资源。先记录缺失的前提条件，再比对输出。

结合成员表阅读[场景表](../evidence/ios/members/cases.tsv)。`row` 指主主题的行。`related` 还可指向先前的[所属类型响应](../evidence/ios/owners/sources.tsv)。关联控件可能是子项或呈现方。需在调用点确认实际接收者。`inspect` 列出该场景建议核对的状态、样式、布局、无障碍或操作。

## 场景和状态

| 场景 · 检查项 | Apple · 记录 | 需保留的条件 | 改变、还原与比对 |
| --- | --- | --- | --- |
| <a id="im01"></a>`IM01` · `entry` | [`windows`](https://developer.apple.com/documentation/uikit/uiwindowscene/windows) · `IMU7634` | 读取实际场景的窗口列表。仅凭列表无法确定前台控制器。 | 启动后打开第二个窗口，恢复后关闭。比对场景、主窗口、顶层控制器、选中标签页和首个焦点目标。 |
| <a id="im02"></a>`IM02` · `identity` | [`accessibilityIdentifier`](https://developer.apple.com/documentation/swiftui/modifiedcontent/accessibilityidentifier%28_:isenabled:%29) · `IMS1658` | 传入 `false` 会保留原标识符。测试字符串不可见。 | 给外观相同的两项不同的初始标识符，仅对一项启用替换。交换后复原，分别记录保留的状态、朗读名称和点按接收者。 |
| <a id="im03"></a>`IM03` · `present` | [`custom(identifier:resolver:)`](https://developer.apple.com/documentation/uikit/uisheetpresentationcontroller/detent/custom%28identifier:resolver:%29) · `IMU5516` · `IC098` | 省略标识符时由系统生成。解析器返回 `nil` 时停靠点失效。高度指安全区域内的值。 | 使用固定标识符。对比悬浮时高度 200 与贴边时 200 加底部边距。改变外部输入使其返回 `nil` 并触发重算，复原后关闭。记录选中的停靠点、拖动柄和焦点。 |
| <a id="im04"></a>`IM04` · `bridge` | [`sizeThatFits`](https://developer.apple.com/documentation/swiftui/uiviewrepresentable/sizethatfits%28_:uiview:context:%29-5tdxh) · `IMS3014` | 一次布局可以提出多个尺寸。返回 `nil` 时使用默认测量。 | 保留宿主，将短标签换成换行标签。比对 `nil` 与显式尺寸后复原。将每个建议尺寸与返回值配对，检查分配的边框和点按位置。 |
| <a id="im05"></a>`IM05` · `change` | [`wrappedValue`](https://developer.apple.com/documentation/swiftui/state/wrappedvalue) · `IMS2457` | 使用真实标签和操作读取的状态值。写入本身无法证明画面变化。 | 展开后收起。每次提交后比对存储值、标签、展开的子项和首个可用操作。更换父项身份后重复。 |
| <a id="im06"></a>`IM06` · `environment` | [`colorSchemeContrast`](https://developer.apple.com/documentation/swiftui/environmentvalues/colorschemecontrast) · `IMS0899` | 从环境读取标准或增强对比度。分别改变外观和对比度。 | 固定文字大小，对比浅色和深色。复原后在系统设置中提高对比度再重复。记录两个同级项的前景、背景、边框和继承的色调。 |

## 控件和操作

| 场景 · 检查项 | Apple · 记录 | 需保留的条件 | 改变、还原与比对 |
| --- | --- | --- | --- |
| <a id="im07"></a>`IM07` · `control` | [`supportsOpacity`](https://developer.apple.com/documentation/swiftui/colorpicker/init%28_:selection:supportsopacity:%29) · `IMS0424` · `IC008` | 此初始化方法中 `supportsOpacity` 默认为 `true`。当前键记录为 `skip`。 | 从透明度 1 开始，比对省略、`true` 和 `false`。可用时尝试 0.5 和 0。取消或恢复绑定。记录可用控件、值、色样和返回的焦点。 |
| <a id="im08"></a>`IM08` · `collection` | [`init(selection:content:)`](https://developer.apple.com/documentation/swiftui/list/init%28selection:content:%29) · `IMS1570` · `IC028` | 先选择确切的重载。区分无绑定、空选择和已选行。 | 固定行身份。选择后在前面插入，滚出再滚回，移除插入项并在允许时清空选择。分别对比单选和多选的键、选中数、偏移和复用高亮。 |
| <a id="im09"></a>`IM09` · `command` | [`primaryAction`](https://developer.apple.com/documentation/swiftui/menu/init%28content:label:primaryaction:%29) · `IMS1618` · `IC029` | 菜单同时有内容和主要操作。区分打开菜单与执行主要操作。 | 触发主要交互，另行打开选项后取消，再禁用控件重试。比对可见项、启用状态、执行次数和焦点恢复。 |
| <a id="im10"></a>`IM10` · `gesture` | [`DragGesture`](https://developer.apple.com/documentation/swiftui/draggesture/init%28minimumdistance:coordinatespace:%29) · `IMS0709` | 此声明显示默认最小距离为 10，坐标为 `.local`。 | 在可滚动父项内沿单轴移动 9、10、11。将阈值改为 0 后重复，取消并返回。记录首次识别位置、滚动归属、平移和最终偏移。 |
| <a id="im11"></a>`IM11` · `transfer` | [`canHandle`](https://developer.apple.com/documentation/uikit/uidropinteractiondelegate/dropinteraction%28_:canhandle:%29) · `IMU2889` | 肯定答复针对所提供的类型。仍需分别确认放置接受与数据交付。 | 分别提供匹配的本地项、不支持的类型以及匹配后取消的项。比对提议、高亮、提交顺序和预览移除，恢复原列表。 |
| <a id="im12"></a>`IM12` · `access` | [`layoutChanged`](https://developer.apple.com/documentation/uikit/uiaccessibility/notification/layoutchanged) · `IMU0893` | 通知可指定 VoiceOver 目标。仅发送通知无法证明焦点实际位置。 | 分别在有和无显式目标时插入校验错误后移除。在兼容设备上比对朗读顺序、语音、无障碍边框和实际下一个激活目标。 |
| <a id="im13"></a>`IM13` · `focus` | [`isFocused`](https://developer.apple.com/documentation/swiftui/environmentvalues/isfocused) · `IMS0930` | 该值指最近的可聚焦祖先，无此祖先时为 `false`。 | 聚焦父项，移除后恢复已聚焦字段。在没有可聚焦祖先的地方重复。分别检查焦点环、响应者、键盘、焦点值和无障碍焦点。 |

## 布局和绘制

| 场景 · 检查项 | Apple · 记录 | 需保留的条件 | 改变、还原与比对 |
| --- | --- | --- | --- |
| <a id="im14"></a>`IM14` · `geometry` | [`EdgeInsets`](https://developer.apple.com/documentation/swiftui/edgeinsets/init%28top:leading:bottom:trailing:%29) · `IMS0833` | 构造参数为 `top`、`leading`、`bottom` 和 `trailing`。分别测量方向边和物理边。 | 按顺序设置 2、5、7、11 的边距。反转布局方向再恢复。比对实际间隔、子项边框、基线、裁剪和点按坐标。 |
| <a id="im15"></a>`IM15` · `text` | [`accessibility5`](https://developer.apple.com/documentation/swiftui/dynamictypesize/accessibility5) · `IMS0787` · [`IMS0790`](https://developer.apple.com/documentation/swiftui/dynamictypesize/large) | 使用动态字体的命名尺寸。不要假设各字体有固定的相同比例。 | 固定宽度，在 `large` 下显示混合文字标签。改为 `accessibility5` 再恢复。比对实际字体、行数、基线、截断、相邻按钮和朗读顺序。 |
| <a id="im16"></a>`IM16` · `paint` | [`mask`](https://developer.apple.com/documentation/quartzcore/calayer/mask) · `IMQ0132` | 默认为 `nil`。蒙版的透明通道决定可见程度。蒙版已隶属父图层时行为未定义。 | 对齐未附着的蒙版。对比无蒙版与透明度 0、0.5、1，再移除。分别取样背景、边缘像素和内部。单独检查命中测试。 |
| <a id="im17"></a>`IM17` · `motion` | [`repeatCount`](https://developer.apple.com/documentation/swiftui/animation/repeatcount%28_:autoreverses:%29) · `IMS0165` · [`IO0896`](https://developer.apple.com/documentation/swiftui/environmentvalues/accessibilityreducemotion) · [`IO0218`](https://developer.apple.com/documentation/quartzcore/calayer/presentation%28%29) | `autoreverses` 默认为 `true`。区分目标值和中间呈现状态。 | 次数设为 2。分别在开始、中点、转折和结束时对比省略与 `false`。在同一时刻中断、恢复，再启用减弱动态效果重复。比对位置和下次命中目标。 |
| <a id="im18"></a>`IM18` · `resource` | [`init(request:scale:)`](https://developer.apple.com/documentation/swiftui/asyncimage/init%28request:scale:%29) · `IMS0232` · `IC006` | 此请求重载标注 iOS 27.0，默认比例为 1。所属类型标注 15.0。 | 目标 SDK 匹配时使用相同的本地字节。比对比例 1 和 2、延迟交付与失败。恢复占位内容，先测量固有尺寸和裁剪，再比较像素。 |
| <a id="im19"></a>`IM19` · `surface` | [`drawableSize`](https://developer.apple.com/documentation/quartzcore/cametallayer/drawablesize) · `IMQ0234` | 默认像素尺寸是图层尺寸乘以 `contentsScale`。仅凭图层尺寸无法确定图像内容。 | 固定边框。改变缓冲区尺寸，遮挡一半表面再揭开。核对呈现帧、像素尺寸和叠放顺序。没有帧时将受影响区域保留为未验证。 |

## 设备和上下文限制

| 场景 · 检查项 | Apple · 记录 | 需保留的条件 | 改变、还原与比对 |
| --- | --- | --- | --- |
| <a id="im20"></a>`IM20` · `handoff` | [`excludedActivityTypes`](https://developer.apple.com/documentation/uikit/uiactivityviewcontroller/excludedactivitytypes) · `IMU1144` | 默认值 `nil` 不排除服务。实际可用性仍取决于内容和系统。 | 展示相同的本地项，排除先前可见的一项服务。取消后清除排除项再打开。无需发送内容，比对应用边界、系统选项和恢复的焦点。 |
| <a id="im21"></a>`IM21` · `platform` | [`zOffset`](https://developer.apple.com/documentation/uikit/uihovergesturerecognizer/zoffset) · `IMU3452` | 归一化距离在最远处为 1，靠近屏幕时趋近 0。不支持的设备也返回 0。 | 确认能力后在兼容设备上比较远、近和离开。另测不支持的设备。核对预览尺寸、指针位置和清除情况，避免把 0 当作接触。 |
| <a id="im22"></a>`IM22` · `legacy` | [`secureTextInput`](https://developer.apple.com/documentation/uikit/uialertviewstyle/securetextinput) · `IMU1177` | 先确认旧警告样式及其实际调用方，再选择比较目标。分类名称无法确定每个成员是否已弃用。 | 仅在构建实际选用时展示空字段，使用虚构输入，清空并取消。与实际替代路径比对遮蔽、焦点和操作。证据不保留输入内容。 |
| <a id="im23"></a>`IM23` · `context` | [`PreviewModifier.body`](https://developer.apple.com/documentation/swiftui/previewmodifier/body%28content:context:%29) · `IMS1894` | 共享上下文用于预览。需确认到达该元素的独立运行路径。 | 移除仅预览的覆盖。通过应用自身场景到达相同可见状态再对比。若无法到达该场景，将预览产物排除在运行结果之外。 |

## 逐个核对成员

| 场景 · 检查项 | Apple · 记录 | 需保留的条件 | 改变、还原与比对 |
| --- | --- | --- | --- |
| <a id="im24"></a>`IM24` · `control` | [`displayedComponents`](https://developer.apple.com/documentation/swiftui/datepicker/init%28_:selection:displayedcomponents:%29) · `IMS0602` · `IC013` | 此日期初始化方法没有范围限制，默认为 `[.hourAndMinute, .date]`。输入规则把 `displayedComponents` 改名为 `mode`。 | 固定日历、区域和时区。在相同时刻比对省略、仅日期、仅时间，编辑再复原。再切换区域，检查字段、选择、顺序和朗读值。 |
| <a id="im25"></a>`IM25` · `control` | [`buttonWithConfiguration:primaryAction:`](https://developer.apple.com/documentation/uikit/uibutton/buttonwithconfiguration:primaryaction:) · `IMU1561` · `IC061` | 此 Objective-C 构造方法标注 15.0。主要操作提供的标题或图像会复制到配置中。 | 配置和操作使用不同的标题和图片。分别移除操作中的字段。比对显示值和单次点按产生的主要事件数，在禁用时重复。 |
| <a id="im26"></a>`IM26` · `control` | [`automaticallyUpdateForSelection`](https://developer.apple.com/documentation/uikit/uibutton/configuration-swift.struct/automaticallyupdateforselection) · `IMU1565` · `IC061` | Apple 为 `plain()`、`gray()` 和 `tinted()` 指定默认值 `true`。其他配置保留待查。 | 保持内容相同，逐个配置选中再取消。对比省略与 `false`。将色调、填充、选择语义和事件次数与临时高亮分开检查。 |
| <a id="im27"></a>`IM27` · `control` | [`showsActivityIndicator`](https://developer.apple.com/documentation/uikit/uibutton/configuration-swift.struct/showsactivityindicator) · `IMU1581` · `IC061` | 指示器替换图像并遵循 `imagePlacement`。标题可能继续显示。 | 从图像和标题开始，打开再关闭指示器，移到另一侧后重复。检查图片移除、间距、文字基线、操作和无障碍值。 |
| <a id="im28"></a>`IM28` · `control` | [`indexPathsForSelectedItems`](https://developer.apple.com/documentation/uikit/uicollectionview/indexpathsforselecteditems) · `IMU1938` · [`IMU1939`](https://developer.apple.com/documentation/uikit/uicollectionview/indexpathsforvisibleitems) · `IC063` | 未选择时文档结果为 `nil`。独立的可见项列表无序，排除辅助视图，没有可见单元格时为 `[]`。 | 保持标题可见。选择单元格，滚出再滚回，取消选择并清空列表。比对选中身份、可见单元格集合和实际布局顺序。逐个检查复用。 |
| <a id="im29"></a>`IM29` · `identity` | [`chartLegend`](https://developer.apple.com/documentation/swiftui/view/chartlegend%28position:alignment:spacing:%29) · `IMS3091` | 此图表修饰符的位置、对齐和间距默认为 `.automatic`、`nil` 和 `nil`。索引分类本身无法描述视觉效果。 | 保持序列和图例相同，对比间距省略、`nil` 和 0。复原后改变宽度。测量图例和绘图区边界、重叠和剩余命中空间。 |

## 需独立保留的证据

| 阶段 | 逐个状态核对 |
| --- | --- |
| 声明 | 核对源码位置和项目编译器选中的声明。区分省略、显式缺失、传入值和未解析输入。 |
| 观测 | 符合条件的官方宿主可提供限于其目标的结果。记录解析值、边框、操作和事件序列及其实际归属。设备专用表面、焦点和系统界面需各自取证。 |
| 转换 | 将观测的实例、最终样式、布局、无障碍、转移和缺口与[版本化模型](source-model.md)比对。无法表达的最终样式保留在 `unmodeledStyle` 中。未访问分支保持未验证。 |
| 绘制 | 先核对共享布局与文字位置，再检查 GPUI 像素。用同一模型分别验证桌面和 WebAssembly。为无法绘制的区域记录原因。 |
| 独立比对 | 使用相同应用与目标独立取得的基准。对比同一时刻的边框、像素、朗读值和下一操作。明确标出缺失图层。 |
| 回归 | 恢复后从全新启动重复。对比增量编辑、干净重建和取消的尝试。记录首个差异、源码修订和残留的旧帧。 |
