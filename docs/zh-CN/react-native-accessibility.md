[English](../en/react-native-accessibility.md) | 简体中文 | [한국어](../ko/react-native-accessibility.md)

# React Native 无障碍设置与可见状态

[环境](react-native-environment.md) · [控件语义](react-native-event-cases.md) · [查询与事件](../evidence/react-native/0.89.1/environment/accessibility.tsv) · [文本和方向](react-native-metrics.md)

[公开 API](https://reactnative.dev/docs/accessibilityinfo)可影响内容、动画、对比度、焦点与操作时间。区分查询偏好、事件载荷、显示开关、实际原生设置与[无障碍树](https://reactnative.dev/docs/accessibility)。以下案例为 `unverified`，未运行辅助技术。

<a id="rn64"></a>

## RN64 · 查询、订阅与变更

表含 `11` 个布尔查询、[`12` 个事件名](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L21)及 [iOS `10` 个和 Android `7` 个映射](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L50)。`queryBranch` 给出原生查询名称或 JS 结果。缺少映射时提供[可移除的空订阅](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L457)。缺失模块可能导致查询被拒绝。区分缺失、拒绝、等待、真与假。

| 输入 | 区分 | 视觉或交互检查 |
| --- | --- | --- |
| [读屏](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L353) | iOS VoiceOver 和 Android 触摸探索。`change` 是 `screenReaderChanged` 的别名。[任意无障碍服务](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L382)为 Android 独立查询，iOS 拒绝。 | 检查焦点次序、分组、标签、角色、状态与动作。别名不另计状态。 |
| [减少动态效果](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/accessibilityinfo/AccessibilityInfoModule.kt#L101) | Android 将过渡倍率的逗号转为小数点再解析。`0` 和 `0.0` 启用该值。缺失或错误值为假。[iOS 交叉淡化](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAccessibilityManager.mm#L451)从 `14.0` 起独立查询。 | 跟踪实际分支和末帧。无对应交叉淡化变更名称，恢复后重查。 |
| [灰度与反色](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/accessibilityinfo/AccessibilityInfoModule.kt#L123) | Android 灰度需要开启色彩校正并设为模式 `0`。反色独立。[高文字对比度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L210)在 iOS 返回假。 | 分别比较组件颜色、合成帧和外部观测的屏幕。截图可能不含显示滤镜。 |
| [iOS 特征](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAccessibilityManager.mm#L425) | 粗体、更深的系统色、降低透明度、边框和交叉淡化查询在 Android 的 JS 边界返回假。 | 每次只改一项。比较字重、换行、焦点边框、半透明度和实际应用响应。 |

<a id="rn65"></a>

## RN65 · 两个标签可能不一致

[第一个 RNTester 示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Accessibility/AccessibilityExample.js#L1508)从假开始，挂载时只查询部分选项。[处理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Accessibility/AccessibilityExample.js#L1536)不读取传入布尔值，直接翻转本地状态。按钮也调用它。[第二个示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Accessibility/AccessibilityExample.js#L1623)使用收到的值及独立异步查询。对比初始已启用、本地点击、连续两个相同事件和延迟查询结果。记录各次提交后的可见标签。不得从本地标签推断系统设置变更。重复事件为建议输入，未在系统上观测。


**具体差异。** 第二个示例传入 [`prefersCrossFadeTransitionsChanged`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Accessibility/AccessibilityExample.js#L1573)。固定版本的两个平台映射都没有该项。首次查询可能填充标签，但订阅不会带来更新。变更偏好后重新查询，与重新挂载对照。即使首次标签相符也保留该差异。

<a id="rn66"></a>

## RN66 · 焦点与播报

1. 在挂载时及目标消失后[请求焦点](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Accessibility/AccessibilityExample.js#L1375)。[JS 路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L477)跳过 iOS `click`。[iOS 挂载分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L342)为 `focus` 发送布局通知。[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/fabric/FabricUIManager.java#L1404)映射 `focus`、`windowStateChange`、`click` 和 `viewHoverEnter`。分别检查接收对象及最终焦点。不得推断操作处理器已执行。
2. 比较[播报选项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L512)省略、排队和打断。[iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAccessibilityManager.mm#L388)处理 `queue`，从 `17.0` 起可将 `priority` 设为 `low`、`default` 或 `high`。分别记录 `announcementFinished` 和成功状态。[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/accessibilityinfo/AccessibilityInfoModule.kt#L282)接收普通消息并检查管理器是否启用。实际播报需另行进行辅助技术观测。

<a id="rn67"></a>

## RN67 · 即将消失的操作

短暂操作对比给定 `2500.5` ms、建议值、所有者实际安排的时长和最后可用帧。[JS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L536)在 iOS 或 Android 方法缺失时保留原时长。[Android 原生](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/accessibilityinfo/AccessibilityInfoModule.kt#L298)截为整数，在 API `29` 之前返回 `2500`。从该级别起请求控件超时，管理器缺失时可返回 `0`。检查导航后取消及焦点是否有效。仅凭 API 响应无法确认操作持续可用。
