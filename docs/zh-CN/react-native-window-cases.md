[English](../en/react-native-window-cases.md) | 简体中文 | [한국어](../ko/react-native-window-cases.md)

# React Native 窗口、键盘与滚动场景

[组件路径](react-native-views.md#cases) · [键盘](#keyboard) · [边距](#inset) · [状态栏](#bar) · [滚动](#scroll)

区分窗口、视口、父节点和屏幕坐标。以下使用同一对齐坐标系中的假设输入以隔离规则。应用前记录实际转换、单位、键盘模式、方向和窗口标识。设备结果及查看器一致性为 `unverified`。

<a id="keyboard"></a>

## RN35 · 保持末尾输入框可见

聚焦 [`KeyboardAvoidingView`](https://reactnative.dev/docs/keyboardavoidingview) 的末尾输入框。初始 `y=80`、高度 `520`、底部调整 `0`。当 `screenY=470`、`keyboardVerticalOffset=20` 时，[计算所用键盘边缘](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L107)为 `450`。重叠量为 `150`。固定其他输入，仅改变 [`behavior`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L244)。

| 分支 | 预计样式变化 | 独立检查 |
| --- | --- | --- |
| `height` | 初始高度减去重叠量为 `370`，`flex=0`。 | 新高度为 `370` 时旧底部量参与计算。`150 + 80 + 370 − 450 = 150`。检查重复布局时的漂移。 |
| `position` | 内层视图得到 `bottom=150`。 | 比较外框、内层起点及 `contentContainerStyle`。 |
| `padding` | 容器得到 `paddingBottom=150`。 | 检查末项、滚动范围和关闭后的原边距。 |
| 省略 | 默认视图分支保留传入样式。 | 单独比较系统窗口缩放。 |

检查临界点及两侧各一个单位。缺少边框数据，或 `screenY=0` 且满足 [iOS 交叉淡化条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L92)时调整为零。在键盘已打开时切换 `enabled`，同时记录存储的底部值与生效值。关闭后再聚焦。比较 [iOS 的事前事件与 Android 的事后事件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L207)、选区及首个稳定帧。

<a id="inset"></a>

## RN36 · 连接输入辅助视图并旋转

- 没有子节点时，iOS 的 [`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L55) 返回 `null`。加入按钮，设置 `nativeID`，并为一个输入框指定相同的 `inputAccessoryViewID`。比较无匹配和重复匹配。[连接到窗口时](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/InputAccessory/RCTInputAccessoryComponentView.mm#L66)查找匹配的输入框。未提供 ID 时搜索辅助内容并请求成为第一响应者。断开后复查。Android 发出警告并返回 `null`。
- 保持聚焦并旋转。查看绝对定位容器与使用窗口宽度的内部 [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L61)。[iOS 更新](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/SafeAreaView/RCTSafeAreaViewComponentView.mm#L44)在每条边的绝对变化都小于 `1 / scale + 0.01` 时跳过。比例 `2` 下固定其他边，比较一边变化 `0.50` 和 `0.52` 的情况。跟踪更新后的[内边距](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/safeareaview/SafeAreaViewComponentDescriptor.h#L25)如何参与布局。在 Android 单独使用 `SafeAreaView` 重复，检查[普通视图分支](react-native-views.md)。


<a id="bar"></a>

## RN37 · 两个画面共享状态栏

[`StatusBar`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L469) 返回 `null`。跟踪窗口效果的所有者、生命周期、优先级及环境。不要为此组件插入空布局框。

| 步骤 | [合并栈](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L147)后的预计请求 | 独立检查 |
| --- | --- | --- |
| 在浅色模式下以 `barStyle=auto` 挂载 A。 | `dark-content`，默认 `hidden=false`。 | 分别记录对比度与边距。 |
| B 挂载时仅传 `hidden=true`。 | A 提供样式，B 请求隐藏。 | 确认原生窗口选择及可见性。 |
| 切换为深色模式。 | 隐藏期间[外观变化](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L383)可能选用 `light-content`。 | 先比较合并请求与原生调用，再判断像素。 |
| 分别在不同轮次替换 B 的样式、弹出 B、弹出 A。 | 恢复 A 的自动值。最后将[默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L249)与先前的命令式修改对照。 | 在同一轮次重复并检查[请求合并](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L426)。 |

iOS 上将[控制器设置及 SDK 条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTStatusBarManager.mm#L95)和[样式调用](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTStatusBarManager.mm#L235)一起核对。Android 上比较 Activity、额外窗口和[忽略的请求](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/statusbar/StatusBarModule.kt#L84)。记录系统版本、窗口所有者、模态状态和系统限制。

<a id="scroll"></a>

## RN38 · 刷新、移动与缩放

1. 在高度受限的 [`ScrollView`](https://reactnative.dev/docs/scrollview) 中放入长内容。连接刷新控件前对比[纵向](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/scrollview/VScrollViewNativeComponents.js#L20)与[横向](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/scrollview/HScrollViewNativeComponents.js#L22)的内容宿主、边距、裁剪和偏移。Android 上用[默认行布局](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L2022)与显式列覆盖确认[挂载选择](react-native-views.md#names)。
2. 在 `refreshing=false` 时下拉。iOS [把控件放在内部](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1973)。Android [克隆外部控件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1989)，拆分样式，此处嵌套滚动默认 `true`。依次接受、延迟和拒绝更新。比较每次父层响应后的 [`setNativeRefreshing`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/RefreshControl/RefreshControl.js#L125)、指示器、滚动位置和稳定内容。
3. 调用 [`scrollTo`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1046) 时仅传 `y=120`。JS 命令给出 `x=0` 并开启动画。改用 `animated=false` 和短内容重复。引用断开时可能停止分发。保留请求位置及实际受限的偏移。
4. iOS 上给 [`scrollResponderZoomTo`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1152) 传入含 `animated=false` 的新可变矩形。函数保存并移除该字段。[命令分发](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1166)检查独立参数。省略该参数时发送 `true`。对照已弃用参数设为 `false` 的情况、命令数据和测得的缩放时间线。Android 条件拒绝此路径。
