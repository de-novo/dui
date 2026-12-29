[English](../en/react-native-value-cases.md) | 简体中文 | [한국어](../ko/react-native-value-cases.md)

# React Native 省略与边界场景

[取值索引](react-native-values.md#domains) · [观测规则](react-native-ui.md#layers) · [之前的场景](react-native-prop-cases.md)

以下预期分支来自 `0.89.1` 源码。固定设备配置和数据。每次更改一个输入，对照前后，恢复后与冷启动比较。分别在 iOS 和 Android 上独立记录实际回调、原生属性、挂载区域、语义和像素。本次没有采集这些结果。

<a id="modal"></a>

## RN11 · 打开与关闭弹窗

1. 分别以省略 `visible`、`undefined`、`null` 和 `false` 冷启动。[类默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L238)为 `true`。初始渲染标记严格比较 `true`。应用类默认值时，省略和 `undefined` 都有宿主候选。显式 `null` 和 `false` 无法通过检查。[原生规范](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/modal/specs/RCTModalHostViewNativeComponent.js#L108)写有 `false`。跳过的宿主收不到值。
2. 省略 `presentationStyle`，将 `transparent` 从 `false` 改为 `true`。[包装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L292)从 `fullScreen` 转到 `overFullScreen`，绕过 `backdropColor`。分别检查下方屏幕和焦点。显式指定不兼容的呈现方式及启用滑动关闭却缺少 `onRequestClose` 的情况归入[开发诊断](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L195)。
3. 分别在父级保持 `true` 和提交 `false` 的情况下请求关闭。iOS [显示条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L275)还读取 `isRendered`，直到[关闭处理](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L315)将其清除。Android 在此处仅读取属性。比较请求、父级更新、宿主移除、最终消失和焦点返回。单独记录中途重开。

<a id="press"></a>

## RN12 · 长按、移动与释放

[Pressable](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L289) 将 `unstable_pressDelay` 传给 `delayPressIn`。启用目标并连接两个回调，保持静止。从获得响应权开始计时。对有限输入，[计时器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L462)把非负激活延迟与[规范化](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L928)后的长按延迟相加。后者最小为 `10` ms。省略长按延迟时，先从 `500` ms 中减去激活延迟，再应用最小值。

| 激活延迟 (ms) | `delayLongPress` (ms) | 获得响应权后计划时间 (ms) |
| --- | --- | --- |
| 0 | — | 500 |
| 100 | — | 500 |
| 100 | 500 | 600 |
| 100 | 0 | 110 |
| 600 | — | 610 |

测试各计时点前后一刻及恰好相等时的两种事件顺序。[移动检查](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L502)要求距离严格大于上限。按[初始上限](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L266)，在按压矩形内比较 `10` 和 `11`，再到外部重复。有处理器且被识别的长按可能抑制[释放时激活](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L755)。[按压结束延迟](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L783)还考虑默认最短按压时间 `130` ms。分别核对按压样式、回调顺序和释放。计划时间无法单独证明派发。

<a id="list"></a>

## RN13 · 插入一行并接近末尾

- [FlatList 注释](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L125)和 [SectionList 注释](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L89)描述了键和索引回退。[共用提取器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizeUtils.js#L246)依次取对象的非空 `key`、`id`、字符串索引。比较仅有 ID、两者皆无和两者都有的行。在开头插入一项。分别记录提取结果、挂载行身份、选择和本地编辑。[多列行](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L556)拼接单元格的键，重新分组可能改变行键。
- 固定可见长度为 `400`。省略 `onEndReachedThreshold` 时，[辅助函数](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedListProps.js#L325)提供 `2`。禁用虚拟化时，[预渲染](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L815)要求距离严格小于 `800`。[优先级计算](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L114)将乘积减半得到 `400`，并使用其他条件。两者均无法决定回调派发。
- 对于[回调](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L1816)，先确保指标有效、没有待处理滚动更新、有处理器且末项在窗口内。每次重新开始，省略时距离 `2` 通过而 `3` 不通过。显式传入 `2` 时 `800` 通过而 `801` 不通过。记录内容长度、[近零修正](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L1838)、重复进入时的抑制和离开后的重置。用首项和 `onStartReachedThreshold` 在起点重复。

<a id="sticky"></a>

## RN14 · 吸顶与下拉刷新

1. 保留 [FlatList 标志](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L162)。省略裁剪时，辅助函数在 Android 上给出 `true`。iOS 由标志决定默认值。另测显式 `false` 和 `true`。加入非空 `stickyHeaderIndices`。即使列表请求 `true`，[Android 内容容器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1867)收到的裁剪值也是 `false`。带吸顶标题的[外部滚动视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1937)收到的 `scrollEventThrottle` 是 `1`。分别统计挂载、附着、可见及被遮挡的行。
2. 加入[刷新控件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1973)。在 iOS 中它位于滚动视图内。在 Android 中它包裹滚动视图并接收外层布局样式。`NP0343` 的说明在此处有额外条件，Android 内层分支将 `nestedScrollEnabled` 默认为 `true`，保留显式 `false`。记录拖动接收方、指示器归属、子项偏移和受控完成。

<a id="keyboard"></a>

## RN15 · 编辑并提交

- 对 `NP0429` 比较省略与 `none`。[Android 包装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L609)在省略时选择 `sentences` 并传给[宿主](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L657)。[原生标注](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/AndroidTextInputNativeComponent.js#L274)指定 `none`。固定键盘语言和类型。请求的大小写模式无法确定实际输入结果。
- 对照 `readOnly=false` 与 `editable=false` 的[优先级](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L923)。前者决定允许编辑。`inputMode=none` 选择[默认键盘类型](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L698)并请求聚焦时不显示软键盘。改变 `enterKeyHint` 与 `returnKeyType` 的组合。分别采集焦点、选区、软键盘和输入文字。Android 拒绝同时提供非空 `value` 和正数个子项。
- 对[提交](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L447)测试省略、`newline`、`submit` 和 `blurAndSubmit`。前两种在单行时解析为 `blurAndSubmit`，多行时为 `newline`。后两种直接传递。在父级拒绝或接受编辑后比较值中的换行、提交次数、失焦和当前焦点。

<a id="spin"></a>

## RN16 · 停止与重启进度指示器

省略 `color` 时，[绑定](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L113)在 iOS 上选择 [`#999999`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L28)，在 Android 上选择 `null`。显式 `null` 会绕过 iOS 绑定默认值。在明暗外观下核对实际颜色。比较边长分别为 [`20` 和 `36`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L181)的 `small` 和 `large`，再在 Android 上传入数值大小 `24`。将零和负数作为边界探测。[外层视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L156)有独立样式。切换 `animating` 和 iOS 的 `hidesWhenStopped`，比较停止及重启后的外层范围、内部绘制、运动与无障碍信息。
