[English](../en/react-native-ios-cases.md) | 简体中文 | [한국어](../ko/react-native-ios-cases.md)

# iOS Fabric 界面场景

[UI 地图](react-native-ui.md) · [iOS 更新](react-native-ios-writes.md) · [复用](react-native-ios-reuse.md) · [案例](react-native-ios-cases.md)

各案例均为 [RN `0.89.1`](react-native-ios-writes.md) 检查提案。固定本地数据，记录同一构建、开关、场景、表面、设备特征、区域、缩放、字体和时点。从干净状态起改一项输入，还原后在[复用对象](react-native-ios-reuse.md)上重复。分别保留声明、宿主输入、实际对象或状态变化、模型转换、布局和两条 GPUI 结果。与独立取得的原生层次、边界、无障碍元素、事件和帧对照。记录首次偏差，将来修复后从干净状态复查。所有比较均为 `unverified`。

<a id="rn154"></a>

## RN154 · 移动、缩放再改变外观

移动圆角卡片但保持尺寸，再以相同百分比平移和原点将宽度加倍。[属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L430)可能基于现有度量解析变换。[布局](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L708)区分仅原点移动并[按新尺寸重算](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L739)。逐步检查角曲线、裁剪蒙版、内容框及命中坐标。由动画控制时加上滤镜、将 `opacity` 设为 `0.5` 并重复。对比[透明度条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L358)和[颜色外观改变](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L204)。保存首帧和稳定后的图层。

<a id="rn155"></a>

## RN155 · 朗读范围和焦点顺序

给可调 `View` 设置替代文字和 `min=20`、`now=50`、`max=80`。移除文字。[取值分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L571)优先文字。数字路径在本地化百分比格式化前使用 `50 / (80 - 20)`，按相对位置计算则是 `(50 - 20) / (80 - 20)`。独立核对暴露字符串、朗读结果和视觉位置。再试不完整的值组。跨度为零仅在允许时作为边界检查。

保持位置，更改 [ID 顺序](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L541)。隐藏一个后代，移除另一 ID，再清空顺序。比较开关、[解析的元素](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L1578)、实际遍历和下一可用动作。还需检查[按角色取值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L1681)。仅凭树输出无法验证朗读。

<a id="rn156"></a>

## RN156 · 乱序到达的文本

在合成文本中选择非空区间。聚焦并输入组合字符。依次重放低于、等于和高于当前原生计数的值。[初始状态](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L361)设置计数。后续状态和[命令](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L649)要求相等。即使命令计数一致，仍需两个[有效原生位置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L666)才能设置选区。将文本版本、待处理编辑、光标、滚动位置和回调对照 [RN150](react-native-android-cases.md#rn150)。

切换[多行](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L913)，检查[复制的状态](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputUtils.mm#L21)，再改变字号类别及键盘外观。按[公开约束](https://reactnative.dev/docs/textinput)另测安全输入。比较 ID 匹配和不匹配时的[辅助视图关联](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/InputAccessory/RCTInputAccessoryComponentView.mm#L71)。重挂后检查聚焦的原生控件与首个可见行。

<a id="rn157"></a>

## RN157 · 字符相同但段落变化

保持文字不变。缩窄段落，放大字体，更改行内附件并移动链接。[状态比较](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L146)可基于上次绘制的状态，并考虑是否有附件。对比[框架更新](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L203)、行片段、基线、选区、链接命中框与[无障碍提供者](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L277)。切换可选性，交换两行并在复用段落上复查。

<a id="rn158"></a>

## RN158 · 键盘显示时旋转

聚焦滚动表单最下方的输入。记录原始及调整后边衬、内容填充、框和偏移。缩放 `2` 时将安全区分别改变一个和两个物理像素。[安全区视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/SafeAreaView/RCTSafeAreaViewComponentView.mm#L44)对各边取整，并将绝对差值与 `1 / scale + 0.01` 比较。以上次保存的填充为基准核查严格阈值。单独检查[内容调整](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollContentViewComponentView.mm#L52)。

启用[键盘调整](https://reactnative.dev/docs/scrollview)，使内容宽度依次小于、等于和大于框宽。[原生条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollViewComponentView.mm#L219)在内容更宽时跳过。于 `1 / 60` 秒附近用 `0`、`16`、`17` ms 测试[事件节流](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollViewComponentView.mm#L410)。对比原生设置、回调时刻和帧移动。挂起后将[上、左修正](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollViewComponentView.mm#L523)与该段未检查的下、右边对比。

<a id="rn159"></a>

## RN159 · 首次刷新和开关初值

打开正在刷新的列表。修改标题、偏移和色调。比较[属性应用](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTPullToRefreshViewComponentView.mm#L95)、[窗口内布局](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTPullToRefreshViewComponentView.mm#L171)与[程序调整的偏移](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTPullToRefreshViewComponentView.mm#L232)。停止刷新，分离并返回。布局可用前可能已请求显示指示器。核对回调次数、可见性和首项位置。

在首行使用[开关重放](react-native-switch.md)。[初次赋值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L76)无动画，后续变更可有动画。[事件路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L106)检查保存值和发射器。[命令](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L142)请求动画。测试父级接受、拒绝、禁用与复用。分别保留滑块位置、色调、启用状态和回调。

<a id="rn160"></a>

## RN160 · 模糊处理时更换图片

使用边缘颜色不同的本地图片 A 和 B。对 A 请求模糊。先返回 B，再反向重复。分开[观察者更换](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L114)、[响应标识](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L144)、[加载事件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L157)和[延后显示](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L175)。接收时的观察者检查未在该模糊完成块中再次出现。覆盖 A 已入队、B 已显示、A 完成的顺序，再分别重新分配和复用。逐处核查对象和像素。晚到结果覆盖仍是假设。

去掉模糊，改变[重复与端部边衬](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L166)重试。让旧观察者、当前观察者依次传入[失败](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L201)。比较占位、清空、边缘与事件顺序。

<a id="rn161"></a>

## RN161 · 关闭已挂接的面板

在挂到窗口之前开启可见性。对比 [JS 保留条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L275)和[原生呈现](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Modal/RCTModalHostViewComponentView.mm#L175)。切换透明度、方向和滑动权限。分别记录[尝试关闭](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Modal/RCTModalHostViewComponentView.mm#L337)、[交互关闭完成](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Modal/RCTModalHostViewComponentView.mm#L345)、请求处理和[关闭完成回调](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Modal/RCTModalHostViewComponentView.mm#L197)。检查场景层次、背景变暗、焦点与重开后的首个输入目标。对照 [RN153](react-native-android-cases.md#rn153)。

<a id="rn162"></a>

## RN162 · 查询隐藏行也会改变状态

在实际挂载 `VirtualView` 的分支中记录[初始模式和渲染状态](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/VirtualView/RCTVirtualViewComponentView.mm#L61)。经过隐藏、预渲染和可见状态。重复相同模式再反向移动。比较目标和阈值矩形、[同步与异步传递](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/VirtualView/RCTVirtualViewComponentView.mm#L165)、挂接子项及首个可见帧。单独保留被抑制的转移。

在新进程中先捕获视觉状态。另起运行在采样前查询[无障碍计数和焦点项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/VirtualView/RCTVirtualViewComponentView.mm#L96)。二者均可调用带静态标志的[取消隐藏方法](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/VirtualView/RCTVirtualViewComponentView.mm#L214)。记录由观测引起的变化。不能将这些帧合并为同一初始画面。单独保留未解决的实验名称。
