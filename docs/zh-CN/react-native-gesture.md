[English](../en/react-native-gesture.md) | 简体中文 | [한국어](../ko/react-native-gesture.md)

# React Native 手势归属、键盘与返回

[UI 地图](react-native-ui.md) · [输入](react-native-actions.md#fields) · [触摸与窗口](react-native-gesture.md) · [动画](react-native-motion.md) · [系统界面](react-native-system.md)

先看 [RN12](react-native-value-cases.md)、[RN22](react-native-event-cases.md) 和 [RN35](react-native-window-cases.md)。此处增加信号、时序与归属检查。区分事件和显示帧时钟。原生结果均为 `unverified`。

<a id="rn68"></a>

## RN68 · 按下、保持和释放

使用[长按示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Pressable/PressableExample.js#L163)和 [`Pressable`](https://reactnative.dev/docs/pressable)。追踪[包装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L287)及 [`usePressability`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/usePressability.js#L32)。初始缺少配置时可能无处理器。创建后空配置跳过重新配置。卸载时清理待处理工作。结合[信号索引](../evidence/react-native/0.89.1/actions/signals.tsv)与[释放条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L687)。没有响应者 ID 时释放会提前返回。

| 获得响应权后的输入 | 源码预测单位为 ms | 对照证据 |
| --- | --- | --- |
| [延迟](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L462) | `unstable_pressDelay` 传给 `delayPressIn`，最小和回退为 `0`。[长按](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L471)在此基础上至少增加 `10`。省略时先用 `500` 减初始延迟再应用下限。 | 初始延迟 `100` 下对照省略、`0` 和 `800`。预计到期时间为 `500`、`110`、`900`。检查各时点之前、当时和之后及任务顺序。 |
| [过早释放](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L749) | 在内部尚未激活时释放可能立即激活并去激活。存在长按处理器且仍在内部活跃长按时释放会抑制普通按压。 | 分开统计 `onPressIn`、`onLongPress`、`onPress` 与 `onPressOut`。移除长按处理器后重试。终止走独立路径。 |
| [去激活](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L781) | 取剩余 `minPressDuration` 和规范化 `delayPressOut` 中较长者。[默认最短时间](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L257)为 `130`。 | 激活后 `40` 释放，无附加延迟。检查剩余 `90`，再在到期前开始新按压并核对取消。 |

<a id="rn69"></a>

## RN69 · 首次命中与保留区域边界

1. 首次命中记录父项裁剪和重叠的同级顺序。获得响应权后[测量矩形](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L846)按 `hitSlop` 和 `pressRetentionOffset` 扩大。默认上左右为 `20`、下为 `30`。检查缺一边、显式 `0` 和各边内侧、边上与外侧。比较为严格不等。缺少实测区域时移动检查提前结束。
2. 保持在内部，[从激活位置移动](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L502)正好 `10` 和稍远。只有后者超过默认长按取消距离。离开区域也会取消计时器。检查释放前重入。[点击](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L531)对 `pointerType` 和嵌套目标有不同抑制规则。验证无障碍激活，避免重复计算指针按压。


<a id="rn70"></a>

## RN70 · 拖动失去响应权

1. [示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PanResponder/PanResponderExample.js#L21)从 `20` 和 `84` 开始平移。接受开始和移动，获权时标为按下，释放时清除。此配置没有相应终止回调。比较释放与滚动容器接管。检查取消后的按压外观。绘制和命中位置与布局框分开测量。
2. 对 [`PanResponder`](https://reactnative.dev/docs/panresponder) 记录[协商](https://reactnative.dev/docs/gesture-responder-system)、目标、捕获与冒泡决策。[请求处理器省略](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Interaction/PanResponder.js#L423)时默认假。获权时阻止原生响应者和[允许终止](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Interaction/PanResponder.js#L524)默认真。[`stateID`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Interaction/PanResponder.js#L411)作为观测标识保留。该值使用随机数，不能单独作为稳定源码标识。
3. 增加第二指再抬起第一指。比较获权质心、活动数量、[累计位移和速度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Interaction/PanResponder.js#L354)及[同时间戳抑制](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Interaction/PanResponder.js#L497)。对照重渲染后的新响应者。保留重置前所有者回调的最后样本。缺少时间差时无法对比速度。

<a id="rn71"></a>

## RN71 · 键盘显示时调整尺寸

比较[事件示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Keyboard/KeyboardExample.js#L35)和 [`Keyboard`](https://reactnative.dev/docs/keyboard)。聚焦最后一个输入框，打开、改变面板高度、旋转并关闭。在同一坐标系比较焦点、[遮挡和补偿](https://reactnative.dev/docs/keyboardavoidingview)、滚动偏移、最后可见行和光标。`dismiss()` 是请求。[JS 缓存](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/Keyboard.js#L79)在 `keyboardDidShow` 与 `keyboardDidHide` 时更新。逐次对比 `isVisible()` 和 `metrics()` 与实际边界。

- [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTKeyboardObserver.mm#L122)提供显示、隐藏与帧变化的前后通知。记录[起止帧、是否来自本应用、毫秒时长和缓动](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTKeyboardObserver.mm#L165)。单独的帧事件可能无法刷新缓存的显示事件。
- [Android 根](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/ReactRootView.java#L934)使用 IME 可见性及扣除系统栏后的底部边距。高度变化可再次发送显示事件。缺少边距可能跳过检查。[时长 `0` 和缓动 `keyboard`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/ReactRootView.java#L1061)不会通过要求非零时长的 [`scheduleLayoutAnimation`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/Keyboard.js#L146)安排更新。

<a id="rn72"></a>

## RN72 · 返回、模态与所有者拒绝

[RNTester](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L124)存在活动模块时处理硬件返回请求，否则拒绝。加入两个不同处理器，再重复注册同一个处理器。[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/BackHandler.android.js#L23)从最新开始直到出现真值响应。无人处理时委托默认路径。[注册](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/BackHandler.android.js#L71)按函数标识去重。移除后比较，再用[模态](https://reactnative.dev/docs/modal)重复。[对话框](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostView.kt#L297)有自己的关闭请求。[`BackHandler`](https://reactnative.dev/docs/backhandler)无法证明模态已关闭。分别检查接受和拒绝后的可见性、返回栈与恢复焦点。[iOS 回退](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/BackHandler.ios.js#L26)提供空操作方法。单列 iOS 关闭手势。
