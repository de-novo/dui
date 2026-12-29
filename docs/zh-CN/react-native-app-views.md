[English](../en/react-native-app-views.md) | 简体中文 | [한국어](../ko/react-native-app-views.md)

# React Native 应用专有视图与标签布局

[UI 地图](react-native-ui.md) · [应用视图与标签](react-native-app-views.md) · [控件与命令](react-native-app-controls.md) · [子视图与嵌套根视图](react-native-app-roots.md)

[开关界面](react-native-screen.md)中的开关本身可能正确，点击位置却有偏差。分别跟踪窗口、应用外框与内容区域。对照 [RNTester](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L39) `83347d9dad0e9049beaa0ed77826832534af0bc2` 与[分析基准中的 dui](https://github.com/de-novo/dui/tree/51982299e8c7c24a7c6e312c977dda1eee606258/docs)。下列场景仅为提案。挂载、事件、截图与无障碍结果均为 `unverified`。

<a id="app-inventory"></a>

## 应用定义的宿主

[宿主清单](../evidence/react-native/0.89.1/app/hosts.tsv)在应用的 `288` 个 JS 与 `4` 个 Flow 辅助文件中核对 `codegenNativeComponent`、`requireNativeComponent` 和 `NativeComponentRegistry.get` 的直接调用，分别为 `3`、`4`、`0` 处。`7` 个名称与 [`32` 个公开组件](react-native-entry.md)和[独立包](react-native-companions.md)分开。仅列显式字段，排除展开。短横线表示在此范围内未找到对应路径。动态别名与链接的第三方库需独立证据。

| 界面 | iOS | Android |
| --- | --- | --- |
| [导航](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L335) | [`RNTesterTabsIOS`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTabsIOSNativeComponent.js#L52)，排除 Android | [含文字和图片的 `Pressable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterNavbar.js#L33) |
| 布局信号 | [`View`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/ReportFullyDrawnView/ReportFullyDrawnView.js#L15) | [`RNTReportFullyDrawnView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/ReportFullyDrawnView/ReportFullyDrawnView.android.js#L11) |
| [`NewArchitectureExample`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/NewArchitecture/NewArchitectureExample.js#L28) | [Fabric 与旧版视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L151) | [两种管理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L153) |
| [`FabricInteropLayer`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L156)、[`RCTRootViewIOSExample`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L295) | `1` 个自定义容器，`2` 个嵌入式应用 | 示例目录中无对应注册 |

将 [Fabric 名称](https://reactnative.dev/docs/fabric-native-components-introduction)与 [`AppSpecs`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L41)、[iOS 依赖](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/Podfile#L56)、[有条件的组件映射](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/SceneDelegate.mm#L115)和 [Android 管理器查询](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/java/com/facebook/react/uiapp/RNTesterApplication.kt#L81)核对。另一 [iOS 管理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/NativeComponentExample/ios/RNTMyNativeViewManager.mm#L18)也导出 `RNTMyNativeView`，命令较少。为每个挂载保留实际类与架构。把两者都算作可见视图会重复计数。

<a id="rn129"></a>

## RN129 · 选择与重复选择标签

1. 记录 `components-tab`、`apis-tab`、`playground-tab` 的[键、标题、符号和 ID](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L60)。[iOS 只创建一次控制器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L124)。键列表变化会记录错误。相同键更改标题不重建标签项。分别核对[无障碍标识](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L165)、朗读名称与选中状态。
2. 从示例中先点当前标签，再点另一标签。[委托](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L191)可发送键并阻止立即选中。[JS 校验键](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L343)后[分发操作](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L161)。[归约器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterNavigationReducer.js#L71)清除示例和深链，仅在试验页操作时打开 `PlaygroundExample`。重复点击同一标签时，选中项可不变而内容变化。
3. 跟踪 `selectedTab` 回到[共享子视图容器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L176)的过程。未知键保持原位。核对移动前后的父视图与边框，包括[脱离窗口](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L87)。缺少事件发送方或 JS 返回时，转换保持未确认。

<a id="rn130"></a>

## RN130 · iOS 窗口与标签栏的边界

分别在有无深链时比较[高度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L111) `599` 和 `600`。只有较小高度且具备 [`hadDeepLink`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L302) 时请求隐藏栏。[iOS `18` 及以上](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L134)通过控制器无动画操作。之前版本修改栏的隐藏属性。观察实际边框。

[底部栏判定](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L216)要求可见，宽度和最大 Y 分别不小于控制器边界的宽度和最大 Y。下表是按 `top, left, bottom, right` 排列的推算示例。左右边距保留。

| 条件 | 输入 | 事件候选 |
| --- | --- | --- |
| 底部栏，低于[下限](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L26) | `49,3,64,7` | `50,3,65,7` |
| 底部栏，高于下限 | `51,3,84,7` | `51,3,84,7` |
| 隐藏或不满足尺寸条件 | `0,3,84,7` | `16,3,0,7` |
| 同一条件且顶部为正 | `1,3,84,7` | `1,3,0,7` |

从[全 `0` 边距](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L81)开始。复查选中视图已进入窗口但[事件发送方稍后接入](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L205)和[相同边距重复到达](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L234)的情况。跟踪[外层左右和底部内边距与标题容器的顶部内边距](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L349)。标题为空时容器仍保留。旋转后检查首行和末个可点击控件。

<a id="rn131"></a>

## RN131 · Android 选中状态与首次布局

在同一边界检查[栏是否存在](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L374)。显示时，[组件和 API](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterNavbar.js#L132)在模块内失去激活样式，试验页保留。在两种主题、大字体和 RTL 下检查[高度 `65`、图标 `20×20` 或 `30×20`、激活顶边 `2`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterNavbar.js#L159)。分别比较标签边界、触摸区域、焦点顺序和实际选中语义。

[Activity 注册](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/java/com/facebook/react/uiapp/RNTesterActivity.kt#L66)和[信号视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/java/com/facebook/react/uiapp/component/ReportFullyDrawnView.kt#L18)组成报告路径。首次布局先设置标记再尝试移除报告者。缺少匹配的 Activity 时，同一实例在后续布局中不会重试。内容、资源和完成帧须有独立证据。
