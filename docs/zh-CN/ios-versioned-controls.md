[English](../en/ios-versioned-controls.md) | 简体中文 | [한국어](../ko/ios-versioned-controls.md)

# iOS 27 · 哪些输入会改变画面

[Apple 清单](ios-apple.md) · [108 个主题](../evidence/ios/versions/topics.tsv) · [247 个实参位置](../evidence/ios/versions/arguments.tsv) · [SwiftUI](ios-swiftui.md) · [UIKit](ios-uikit.md) · [宿主限制](ios-host.md)

**允许空值的参数在调用时仍可能需要传值。** 给[可接收调整图像的文件查看器](https://developer.apple.com/documentation/swiftui/view/photosreferenceimageviewer%28fileurl:adjustedimage:onprocessingcompletion:%29)传图像或 `nil`。要省略该标签，选择[先前的形式](https://developer.apple.com/documentation/swiftui/view/photosreferenceimageviewer%28fileurl:onprocessingcompletion:%29)。记录绑定、选中的重载和实际显示的图像。调整图像不可读时可能静默回退。

## 确定声明

[`ea5af9e56`](https://github.com/de-novo/dui/tree/ea5af9e5683d67c4872a7aab53a056e645afdcfd) 的[原调查范围](https://github.com/de-novo/dui/blob/ea5af9e5683d67c4872a7aab53a056e645afdcfd/docs/evidence/ios/apple/delta.tsv)有 108 个 Apple 主题、91 个标题。标明的 iOS 引入版本为 27.0 的 71 项、27.1 的 17 项、27.2 的 5 项和 27.3 的 15 项。计数只适用于此次选择。分组页和其链接可能描述相关签名。保留 77 份主响应、12 份分组响应和 19 份替代响应。用 `topic` 关联[原所属类型、标识和摘要](../evidence/ios/apple/members.tsv)。

声明模块为 SwiftUI（73）、PhotosUI（24）、UIKit（8）以及 DataDetection、StoreKit 和 ScreenCaptureKit 各 1 项。用项目工具链确认导入、部署目标、接收类型、约束和所选符号。单独保留之前的 26.5 提取结果。存储的是文档标记，无法据此确定能编译的重载。

| 字段 | 如何读取实参表 |
| --- | --- |
| `id` · `ordinal` | 104 个方法中有 102 个带参数。3 个属性和 1 个结构没有参数行。核对外部标签、内部名称、位置和值类型。区分重复的 `_` 位置。 |
| `default` | 76 个位置显示默认值，其中 38 个为 `nil`。`pass-through` 保留输入项。3 个 `variadic` 位置接收位置列表。另外 168 个未显示默认值。分开测试省略参数和显式指定默认值。 |
| `optional` | 61 个 `top` 位置接受可选值，其中 23 个未显示默认值。15 个 `nested` 位置的绑定或闭包返回值中含可选值。区分缺少绑定和绑定值为 `nil`。`innerOptionals` 还标明 2 个内部实参也可为空的可选相册回调。 |
| `form` · `parameterNote` | 22 个绑定、含 20 个构建器的 68 个闭包位置和 157 个其他值。`inner` 表示内部名称出现在结构化参数说明中。其余 29 个需查看正文或 SDK。`-` 表示该字段缺失。 |

## 每次比较一个变化

固定数据、设备配置与可见起始帧。每次试验后复位。链接编号指向范围内的一份 Apple 响应。各行列出独立运行时的变量与比较项。

### 动作与呈现

| Apple · `id` | 改变条件 | 独立观测 |
| --- | --- | --- |
| [`ID001`](https://developer.apple.com/documentation/swiftui/view/onlongpressgesture%28minimumduration:maximumdistance:inputkinds:perform:onpressingchanged:%29)–[`ID002`](https://developer.apple.com/documentation/swiftui/view/ontapgesture%28count:coordinatespace:inputkinds:perform:%29) | 分别跨过时长 0.5 和距离 10 的边界，再更改输入类型。点按从 `.local` 和 1 次开始。 | 区分按下、识别、取消和报告的坐标。两者均默认 `.all`。 |
| [`ID003`](https://developer.apple.com/documentation/swiftui/view/copyable%28_:%29)–[`ID006`](https://developer.apple.com/documentation/swiftui/view/pastedestination%28for:action:validator:%29) | 复制或剪切同一模拟选区。分别允许全部、部分或零项粘贴。单独改变数据检测。 | 检查命令可用性、原文、焦点和插入顺序。匹配样式可异步更新。稳定后比较下一项辅助功能操作。 |
| [`ID007`](https://developer.apple.com/documentation/swiftui/view/alert%28error:actions:%29-dxc7)–[`ID008`](https://developer.apple.com/documentation/swiftui/view/alert%28error:actions:message:%29-27vbr) | 改变本地化文本和消息构建器的有无，设置并清除绑定的错误。 | 比较标题来源、消息、操作顺序、关闭和选择后重置为 `nil` 的情况。 |
| [`ID009`](https://developer.apple.com/documentation/swiftui/view/dismissalconfirmationdialog%28_:shouldpresent:actions:%29)–[`ID016`](https://developer.apple.com/documentation/swiftui/view/dismissalconfirmationdialog%28_:shouldpresent:actions:message:%29-5eq5n) | 在 iOS 上打开 `shouldPresent`，比较用户关闭与程序关闭。关闭该标志后再试。 | 此处只适用于用户关闭。比较本地化标题形式、消息有无、默认操作、取消及返回焦点。 |
| [`ID017`](https://developer.apple.com/documentation/swiftui/view/documentlaunchsubtitle%28_:%29)–[`ID024`](https://developer.apple.com/documentation/swiftui/view/documentlaunchtitle%28_:%29-obcp) | 从应用名开始，在启动视图和祖先视图分别覆盖卡片标题和副标题。 | 比较实际本地化文本、行数、截断和新建文档目标。 |
| [`ID025`](https://developer.apple.com/documentation/swiftui/view/presentationplacement%28_:%29)–[`ID026`](https://developer.apple.com/documentation/swiftui/view/asyncimageurlsession%28_:%29) | 在表单及另一种呈现方式比较自动、起始和末尾位置。固定本地响应，单独改变图像会话。 | 位置仅作用于表单。记录未被遮挡的内容、占位符、失败和首个可用图像。 |

### 布局与工具栏

| Apple · `id` | 改变条件 | 独立观测 |
| --- | --- | --- |
| [`ID027`](https://developer.apple.com/documentation/swiftui/view/arrangementviewstyle%28_:%29)–[`ID029`](https://developer.apple.com/documentation/swiftui/view/ignoressafearea%28_:edges:alignment:%29) | 更改排列样式，再仅内缩一侧边距。扩展安全区时比较固定内容和填满空间的内容。 | 比较建议尺寸、对齐、未改动的边缘、裁剪和命中区。填满空间时对齐可能没有可见差异。 |
| [`ID030`](https://developer.apple.com/documentation/swiftui/view/onhingechange%28isenabled:_:%29)–[`ID032`](https://developer.apple.com/documentation/swiftui/view/overlayarrangementedge%28_:%29-4tjwn) | 存在铰链时停用再启用更新。分别旋转设有水平和竖直边偏好的覆盖层。 | 记录初始、变化和最终无铰链回调。布局使用排列或预留区域几何。比较横屏水平对齐和竖屏纵向对齐。 |
| [`ID033`](https://developer.apple.com/documentation/swiftui/view/splitarrangementfixedlayoutsize%28horizontal:vertical:%29)–[`ID036`](https://developer.apple.com/documentation/swiftui/view/splitarrangementlayoutsize%28minwidth:idealwidth:maxwidth:minheight:idealheight:maxheight:%29) | 交换同级优先级。测试 0、0.5 和 1 的比例，再给出小于、适合或大于可用空间的点数约束。越界行为待确认。 | 测量两个框和剩余空间。固定偏好仍可缩小。核对余量和高优先级子项的增长。分别按上下限约束横向理想宽度和纵向理想高度。 |
| [`ID037`](https://developer.apple.com/documentation/swiftui/view/defaulttabbarplacement%28_:%29)–[`ID039`](https://developer.apple.com/documentation/swiftui/view/textinputbordershape%28_:%29) | 分别对照固定与自适应标签栏、场景附属视图可用性及输入框与父级的边框范围。 | 此位置偏好不影响 iPadOS 自适应标签栏。分开跟踪场景阶段及附属视图的出现与消失。检查同级边框与焦点环。 |
| [`ID040`](https://developer.apple.com/documentation/swiftui/view/toolbarcontainerbehavior%28_:%29)–[`ID043`](https://developer.apple.com/documentation/swiftui/view/toolbarminimizationsafeareaadjustment%28_:for:%29) | 比较各列独立的栏与合并到父级的操作。给 `navigationBar` 设置 `onScrollDown`，到边缘之前反向滚动，再到达边缘。 | 比较默认反向恢复与 `atScrollEdge`。记录默认安全区调整时集成的顶部标签栏和首个可见行，再禁用调整。不要推广到所有位置。 |
| [`ID044`](https://developer.apple.com/documentation/swiftui/view/toolbaroverflowmenu%28content:%29)–[`ID047`](https://developer.apple.com/documentation/swiftui/view/toolbarverticalcompressionbehavior%28_:%29) | 缩窄工具栏并放大文字。分别更改标题对齐、竖栏行为和压缩优先级。 | 比较标题边界、可见操作、显式溢出项和菜单内焦点顺序。记录设备实际做出的自动选择。 |

### 拖移、滚动与轻扫

| Apple · `id` | 改变条件 | 独立观测 |
| --- | --- | --- |
| [`ID048`](https://developer.apple.com/documentation/swiftui/view/dragconfiguration%28_:%29)–[`ID053`](https://developer.apple.com/documentation/swiftui/view/dragcontainerselection%28_:containernamespace:%29) | 拖动已选和未选项。使用单个标识或数组，再让嵌套容器的命名空间不匹配。 | 比较最近匹配的选择、实际载荷顺序及高亮源行。保留标识类型和键路径。 |
| [`ID054`](https://developer.apple.com/documentation/swiftui/view/draggable%28_:%29)–[`ID062`](https://developer.apple.com/documentation/swiftui/view/draggable%28containeritemid:containernamespace:%29) | 分别改变项目、延迟求值项目、缺失值、预览构建器和容器标识。 | 比较能否开始拖动、预览范围和裁剪。移动中取消，检查预览残留或源项被遮挡。 |
| [`ID063`](https://developer.apple.com/documentation/swiftui/view/dropconfiguration%28_:%29)–[`ID069`](https://developer.apple.com/documentation/swiftui/view/reordercontainer%28for:itemid:isenabled:move:%29) | 移入和移出目标，改变接收条件，分别开关 `isEnabled` 在分区内及跨分区重排。 | 区分源和目标会话更新与已提交移动。取消和放置后比较预留间隙、最终标识、顺序、选择和焦点。 |
| [`ID070`](https://developer.apple.com/documentation/swiftui/view/scrollgestureaxislock%28_:%29) | 使用自动、方向锁定和禁用模式斜向平移。分别在单轴和双轴父容器内放双轴滚动视图。 | 单轴父级转交偏好，双轴父级自行使用。比较两者偏移量和下一个可到达的控件。 |
| [`ID071`](https://developer.apple.com/documentation/swiftui/view/swipeactions%28edge:allowsfullswipe:content:onpresentationchanged:%29)–[`ID072`](https://developer.apple.com/documentation/swiftui/view/swipeactionscontainer%28%29) | 依次展开相邻行并关闭，对无害的首项操作执行完整轻扫。比较普通堆栈与 `List`。 | 默认从末端边缘操作并允许完整轻扫。区分显示回调与执行。`List` 已协调行的收起。 |

### 系统界面与 UIKit

| Apple · `id` | 改变条件 | 独立观测 |
| --- | --- | --- |
| [`ID073`](https://developer.apple.com/documentation/swiftui/view/fileexporter%28ispresented:document:contenttype:defaultfilename:oncompletion:oncancellation:%29)–[`ID075`](https://developer.apple.com/documentation/swiftui/view/offercoderedemption%28options:ispresented:oncompletion:%29) | 分别改变单个文档与文档集合、内容类型和取消操作。优惠码界面限在获准的测试环境中单独观察。 | 导出时检查完成前的关闭和单独的取消路径。记录系统接管和应用反馈。本次分析不购买或保存文件。 |
| [`ID076`](https://developer.apple.com/documentation/swiftui/view/photospicker%28ispresented:selection:selectionrange:selectionbehavior:matching:preferreditemencoding:%29)–[`ID077`](https://developer.apple.com/documentation/swiftui/view/photospicker%28ispresented:selection:selectionrange:selectionbehavior:matching:preferreditemencoding:photolibrary:%29) | 分别测试选择上下限之前、边界及之后。开放范围，再单独改变图库、过滤和编码。 | 开放边界使用系统限制。比较可见项目、选择顺序、数量和确认状态。分开保留返回项和缩略图。 |
| [`ID078`](https://developer.apple.com/documentation/swiftui/view/photospickerautomaticdismissdisabled%28_:%29)–[`ID083`](https://developer.apple.com/documentation/swiftui/view/photospickeronsecondaryaction%28_:%29) | 无实参设置阻止自动关闭，再传假值。使用无法解析的容器标识，更改元数据选项并分别按下按钮。 | 修饰符默认值为真。无法解析的标识按 `nil` 处理。比较操作回调、项目、保留的选择及选择器是否仍可见。 |
| [`ID084`](https://developer.apple.com/documentation/swiftui/view/photospickerprompt%28_:%29)–[`ID087`](https://developer.apple.com/documentation/swiftui/view/photospickertitle%28_:%29) | 分别改变提示、标题和搜索文字。区分专用类型与字符串搜索输入。 | 在大字号下比较显示文字、换行、结果、清空和焦点。 |
| [`ID088`](https://developer.apple.com/documentation/swiftui/view/photosreferenceimageviewer%28asset:adjustedimage:onprocessingcompletion:%29)–[`ID095`](https://developer.apple.com/documentation/swiftui/view/photosreferenceimageviewer%28pickerresult:onprocessingcompletion:%29) | 区分资源、文件、选择项和选择结果。用可丢弃的数据比较原图、调整图和不可读取的调整图。 | 核对弹层、实际图像和完成结果标识。处理结果可能替换原始内容。不得对用户图库执行破坏性比较。 |
| [`ID096`](https://developer.apple.com/documentation/swiftui/view/photossharedalbumcreationsheet%28ispresented:defaulttitle:defaultsharingpolicy:photolibrary:oncompletion:%29)–[`ID099`](https://developer.apple.com/documentation/swiftui/view/photossharedalbumpostingsheet%28ispresented:items:defaultalbumidentifier:photolibrary:completion:%29-9fot8) | 分开创建、定制和发布界面。使用缺失或有效的标识，比较结果数组和项目数组。分享前停止。 | 创建策略为 `nil` 时默认为私密。定制在呈现时需要标识。取消创建或定制会跳过完成回调。检查发布时手动选相册。 |
| [`ID100`](https://developer.apple.com/documentation/swiftui/view/recordingeditor%28_:%29) | 提供本地录制 URL，再关闭编辑器。 | 比较编辑界面、绑定重置为 `nil` 及返回焦点。 |
| [`ID101`](https://developer.apple.com/documentation/uikit/uiview/reservedregion)–[`ID102`](https://developer.apple.com/documentation/uikit/uiviewcontroller/arrangementviewcontroller) | 在控制器间移动视图，并移入和移出预留区域。 | 分别记录最近的排列所属控制器与实际占用区域。区域类型本身不提供矩形。 |
| [`ID103`](https://developer.apple.com/documentation/uikit/uiviewcontroller/childforpreferredverticalbarbehavior)–[`ID104`](https://developer.apple.com/documentation/uikit/uiviewcontroller/preferredverticalbarbehavior) | 提供子控制器偏好，再移除子控制器并比较自动与禁用竖栏。 | 没有选中的子控制器时检查本控制器偏好。分开记录生效的控制器和可见栏。 |
| [`ID105`](https://developer.apple.com/documentation/uikit/uiviewcontroller/registersceneaccessory%28_:%29)–[`ID108`](https://developer.apple.com/documentation/uikit/uiviewcontroller/unregistersceneaccessory%28_:%29) | 保留附属视图注册值。分别以 `[]` 和包含非活动区域的条件查询重叠区域。单独请求栏更新。呈现时注销。 | 默认只计视图坐标内的活动重叠区域。检查区域变化后约束更新、栏边界刷新及已注册附属视图的关闭。 |

## 保留证据

固定项目构建和部署目标。区分应用帧、系统界面、回调与返回首帧。保持内容不变，重复冷启动、单次交互、深色外观和放大文字。除矩形、文本和像素外还要比较辅助功能名称、角色、顺序及下一个可用操作。单独记录中断与硬件缺失。

[模型转换](mobile-model.md)保留观测到的生效值、坐标系、顺序和标识。预留区域可能只与部分视图相交，统一内边距会丢失该差异。单凭呈现标志无法得知所有者、返回值和恢复的焦点。明确记录缺失项。分别核对独立应用参考、转换模型与两个渲染器。本次分析未运行应用。执行和渲染均未验证。
