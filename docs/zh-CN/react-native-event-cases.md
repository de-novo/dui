[English](../en/react-native-event-cases.md) | 简体中文 | [한국어](../ko/react-native-event-cases.md)

# React Native 事件与状态场景

[字段路径](react-native-events.md#join) · [条件](react-native-value-cases.md) · [证据规则](react-native-ui.md#layers)

对每个拟议探测保留平台、构建、实例与挂载代次、输入顺序、回调数据、父级决定、后续宿主值、语义、几何和图像。回调请求无法证明变更已提交。缺失阶段保持 `unverified`。以下均为基于 `0.89.1` 源码的预期。

<a id="switch"></a>

## RN17 · 切换、接受、拒绝与复原

1. 从 `value=false` 切换一次。[变更处理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L203)向 `onChange` 传递事件（`NP0377`、`NE091`），再向 `onValueChange` 传递布尔值（`NP0378`），然后保存原生上报值。调用不等待处理器的异步结果。分别记录调用与完成顺序。
2. 父级接受 `true` 或保留 `false`。不一致时，[布局效应](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L211)仅在有可用引用时请求校正。[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitchManager.kt#L128) 在校正期间移除监听器。[iOS 处理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L106)在发送方值与属性一致或无发送器时返回。核对滑块中间位置、最终轨道颜色、播报和重复回调。单独测试父级响应前重新挂载。
3. 省略 `disabled` 并设置 `accessibilityState.disabled=true`。[Android 分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L231)根据合并值计算 `enabled`。[iOS 分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L264)同时传递原始 `disabled` 和合并后的语义。在各系统比较无障碍激活与实际触摸。显式设置 `disabled=false` 再重复。

<a id="edit"></a>

## RN18 · 编辑、选择与迟到的响应

- 从 `ABCD` 开始，只给出 `start=1`。[规范化](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L266)也把终点设为 `1`。比较从 `1` 到 `3` 的选区和替换选区的编辑。[包装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L393)先调用 `onChange`，再调用 `onChangeText`。保存原生文本和事件计数之前再次检查引用。让处理器卸载输入框后重复。单独追踪 `onSelectionChange`。
- 接受编辑，再保持先前字符串重复。[同步步骤](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L201)比较原生值与所给值后请求 `setTextAndSelection`。分别记录命令的事件计数、选区两端与后续文本事件。

| 原生计数 `7` | [iOS 命令](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L649) | Android [文本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L780)与[选区](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L509)计数检查 |
| --- | --- | --- |
| 6 | 返回 | 拒绝 |
| 7 | 继续 | 通过 |
| 8 | 返回 | 通过 |

超前计数只用于探测判断边界。通过不保证可见更新。检查 [Android 命令处理](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactTextInputManager.kt#L173)、范围有效性、焦点、输入法组字、选区和最终显示文字。比较普通文本与组字输入，不从索引推断用户看到的字符数。

<a id="layout"></a>

## RN19 · 改变标签宽度与字号

1. 在固定父容器内把宽度从 `200` 改到 `160` 再恢复。增大字体比例后重复。沿 `NE253` 和 `NE251` 读取 `NP0075` 的 [`nativeEvent.layout`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L73)。将相对父级的位置和尺寸与挂载区域比较。有滚动或变换时，须先转换坐标再与截图比较。
2. 重复相同区域，再在派发前更新两次。[发送器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewEventEmitter.cpp#L81)可抑制重复，并让待派发任务采用最新区域。[JS 派发路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/uimanager/UIManagerBinding.cpp#L124)丢弃空载荷，在有事件目标且实例句柄已定义时可添加 `target`。分别比较[公开示例](https://reactnative.dev/docs/layoutevent)、声明结构和实际载荷。
3. 对 `NP0407` 比较[行结构](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L64)（`NE256` → `NE252` → `NE251`）、行数、文字、上升部、下降部、裁剪和最终字形。即使外层区域不变，也保留逐行指标。缺少字体或原生观测时保持待验证。

<a id="range"></a>

## RN20 · 读取范围并调用无障碍操作

1. 用 `NE132` 表示状态，用 `NE133` 表示[范围](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewAccessibility.js#L198)。从最小值 `20`、当前值 `40`、最大值 `100` 开始。[View](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L99) 逐项优先采用非空 ARIA 输入。试验 `aria-valuenow=0`、在 `mixed` 上设置 `aria-checked=false` 及移除。即使后续范围检查失败，此处也应保留零或假值。
2. 在无文字的初始范围内，[iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L569) 将 `40 / (100 − 20) = 0.5` 传给百分比格式化器。相对位置 `(40 − 20) / (100 − 20) = 0.25` 是单独的对照值。[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/ReactAccessibilityDelegate.kt#L144) 以整数读取，要求跨度为正且当前值位于含两端的范围内才能设置范围信息。测试端点、越界一步、缺少端点、零跨度、小数和显式文字覆盖。分别记录原生无障碍对象与实际播报。iOS 零跨度情况保持未解析。
3. 提供操作名称和本地化标签（`NE130`）。将[发送的名称](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewEventEmitter.cpp#L14)与 `NE131` 对照。不能要求所有发送方提供可选字段 `value`。用 [`aria-hidden`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L84) 隐藏组再恢复，独立于画面不透明度检查后代遍历、焦点和激活。

<a id="window"></a>

## RN21 · 滚动显示一行

固定视口高度 `400`、条目长度 `100` 和可见长度 `50`。阈值为 `50` 时，[条目覆盖率](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L342)达到 `50%`，而视口覆盖率为 `12.5%`。比较可见长度 `49`、`50` 和 `51`。辅助函数先判断完全可见的情况。分别检查[向下取整的边缘](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L145)、无重叠和单元测量值缺失。

比较[默认对象](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L92)和传入的空对象。[阈值检查](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L120)要求恰好一种模式。设置 `waitForInteraction` 和 `minimumViewTime`（`NE005`），测试交互前后，再在[计时器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L247)触发前滚出。用 `NE001` 对照 `NE028` 的[当前键和变更键](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L304)。将离开窗口的旧键、重复键和裁剪行同实际像素可见性分开。

<a id="pointer"></a>

## RN22 · 在滚动后的子项上移动两个触点

沿 `NE259`、`NE258` 和 `NE257` 追踪 `NP0248`。[指针载荷](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/PointerEvent.cpp#L14)用客户端坐标作为页面坐标，单独提供偏移和屏幕位置。保持一个触点、移动另一个，滚动父级后取消。依序记录指针标识、主触点标记、压力、命中目标、坐标原点和取消。

对 `NP0276` 分开记录响应事件外层（`NE248`、`NE241`）与 `NE260`。[触摸发送器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/TouchEventEmitter.cpp#L27)还填入[声明结构](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L242)中没有的 `targetTouches`，在有变更触点时提取其中一个的值。按标识比较各触点集合。不能假定首个变更触点就是主指针，或认定触摸必然产生[完整按压](react-native-value-cases.md#press)。
