[English](../en/react-native-switch.md) | 简体中文 | [한국어](../ko/react-native-switch.md)

# React Native 开关从状态持有者到原生视图

[UI 地图](react-native-ui.md) · [项目与 CLI](react-native-screen.md) · [开关路径](react-native-switch.md) · [界面场景](react-native-screen-cases.md)

[`Switch`](https://reactnative.dev/docs/switch) 由上层控制。截图时要确认持有者提交值后原生视图已稳定。请求值、事件数据、持有者状态、最终原生值、无障碍状态与像素独立观测。下列路径依据[固定版本](react-native-screen.md#pins)源码推断。

<a id="ownership"></a>

## 识别两个控件

| 实例 | 值持有者 | 相邻文本 | 轨道输入 |
| --- | --- | --- | --- |
| [`on-off-initial-off`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L55) | `falseSwitchIsOn` | `on-off-initial-off-indicator` | `false` → `purple`, `true` → `yellow` |
| [`on-off-initial-on`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L70) | `trueSwitchIsOn` | `on-off-initial-on-indicator` | 省略，在设备上确认 |

[初始状态](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L44)按行是 `(false,true)`。各回调改动自己的字段。[相邻文案](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L19)从相同字段读出 `Off` 或 `On`，是单独的文本节点。可见文本、自动化 ID、无障碍名称与朗读的值可能不同。逐项记录，也要记录缺失名称。

[行布局](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L25)要求 `row`、`space-between`、`center` 和 `marginBottom` `10`。测量外行、各控件布局框、滑块绘制区、触摸区、文本基线、间距及末尾外边距。保留方向、裁切、密度、像素取整与祖先内边距。标签变宽可能先缩小间距，再改变行数。

<a id="control"></a>

## 点击生效或被拒绝的路径

1. [JS 收到变化](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L203)。有回调时，先向 `onChange` 传事件，再向 `onValueChange` 传原生布尔值，随后封装层记录原生值。`basic` 只提供后者。保留重复数据和发起宿主标识。
2. [布局效果](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L211)把 `value === true` 与最近的非空原生报告比较。若不符且活动引用提供 `setNativeProps`，JS 在 Android 请求 `setNativeValue`，在 iOS 请求 `setValue`。另行核对是否产生第二次事件以及动画是否完成。
3. [禁用优先级](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L231)中显式 `disabled` 优先于 `accessibilityState.disabled`，包括 `false`。只有后者时 Android 收到推导的 `enabled`，iOS 同时收到原始 `disabled` 和调整后的无障碍状态。分别核对原生启用值、实际操作和辅助结果。两端默认角色为 `switch`，申请初始响应并拒绝终止请求。

<a id="platform"></a>

## 对比原生测量与效果

| 证据 | iOS | Android |
| --- | --- | --- |
| 尺寸 | [主线程缓存固有尺寸](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Base/RCTUtils.mm#L422)，[影子节点测量](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/switch/iosswitch/react/renderer/components/switch/IOSSwitchShadowNode.mm#L22)仅给宽度加 `2`。 | [测量](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitchManager.kt#L108)采用新控件、`showText=false`、两轴 `UNSPECIFIED` 和像素到 DIP 的换算。 |
| 样式 | [封装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L264)先给 `alignSelf: flex-start`，再用调用者样式。可选 `ios_backgroundColor` 和半径 `16` 在后。[轨道和滑块着色](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L86)分开看。 | [封装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L238)传 `on`、各轨道颜色、当前着色以及滑块色。[分状态设置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitch.kt#L93)依赖选中状态。 |
| 提交 | [首次无动画，后续变化有动画](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L76)，[回退指令](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L140)也请求动画。 | [本地变化](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitch.kt#L32)后在 [JS 同步](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitch.kt#L84)前限制后续变化。[程序更新](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitchManager.kt#L128)时暂时移除监听。 |
| 操作 | [值相同或无发送器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L109)时停止事件。[内部 `UISwitch`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L123)为无障碍元素。 | 检查[启用设置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitchManager.kt#L49)、[监听分发](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitchManager.kt#L138)、表面、标签及原生选中值。 |

dui 保留[持有者和操作](react-native-events.md)、各平台带单位的固有测量、布局框、轨道、滑块、背景、过渡阶段和语义。未决平台色保持未决。已确定但无槽位的样式归入 `unmodeledStyle`，另记角色、操作或测量缺失。仅有颜色相同的矩形无法验证原生控件。
