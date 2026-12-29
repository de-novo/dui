[English](../en/react-native-appearance.md) | 简体中文 | [한국어](../ko/react-native-appearance.md)

# React Native 当前画面的外观变化

[环境](react-native-environment.md) · [值处理](react-native-processing.md) · [主题](#scheme) · [颜色](#color) · [回到前台](#resume)

以下为 [`0.89.1`](react-native-entry.md#inputs) 的对比建议。固定画面、数据、几何、字体及控件状态。分别记录应用覆盖、系统有效特征、JS 快照、提交树、解析颜色及像素样本。各观测仍为 `unverified`。

<a id="scheme"></a>

## RN55 · 覆盖与重置

1. 固定系统浅色偏好。比较 [`Appearance`](https://reactnative.dev/docs/appearance) 与 [`useColorScheme`](https://reactnative.dev/docs/usecolorscheme) 在[示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Appearance/AppearanceExample.js#L139)中的结果。应用固定为 `dark`，改变系统偏好，再回到 `auto`。用同样取消覆盖的弃用值 `unspecified` 重试。原生事件后对照新快照。
2. [JS 状态](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Appearance.js#L46)延迟初始化并缓存偏好。缺失原生模块时 `getColorScheme()` 为 `null`，[设置函数](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Appearance.js#L113)无效。设置函数写入快照，[`appearanceChanged`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Appearance.js#L68)通知订阅者。[钩子](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/useColorScheme.js#L33)读取外部存储。检查旧读值、重复更新和卸载时取消订阅。
3. [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAppearance.mm#L44)考虑覆盖、偏好启用状态和特征来源。未知样式回退浅色。按场景追踪[窗口覆盖](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAppearance.mm#L112)。[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/appearance/AppearanceModule.kt#L69)可使用提供者覆盖或活动及应用上下文。[夜间模式请求](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/appearance/AppearanceModule.kt#L85)与配置变化事件可能不同步。
4. [应用](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L270)仅在 `dark` 时选择深色主题。`null` 走浅色分支。独立比较[分组背景](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L317)与标签。此回退仅属于该应用，不能推广到未解析的平台颜色。

<a id="color"></a>

## RN56 · 命名颜色、未命中与透明

[`PlatformColor`](https://reactnative.dev/docs/platformcolor)传递有序名称。[参数解析器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/parsePlatformColorArgs.js#L17)接受末尾选项对象内的字符串 `fallback`。较早的对象或错误选项会被忽略，开发模式会诊断。名称仅采集字符串。同状态检查[实际边框](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PlatformColor/PlatformColorExample.js#L323)与[透明度示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PlatformColor/PlatformColorExample.js#L376)。

| Fabric 分支 | 顺序与边界 | 反例 |
| --- | --- | --- |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/platform/ios/react/renderer/graphics/RCTPlatformColorUtils.mm#L195) | 每个名称先找命名颜色，再查语义颜色。全部未命中才进入 [CSS 颜色回退](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/platform/ios/react/renderer/graphics/PlatformColorParser.mm#L74)。 | 透明匹配仍优先。有效透明回退也保留。没有可用结果则返回 `clearColor()`。保留透明原因。 |
| [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/fabric/FabricUIManager.java#L589) | 检查表面上下文、[`@` 资源或 `?` 主题属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/bridge/ColorPropConverter.kt#L166)及[按表面和有序路径的缓存](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/platform/android/react/renderer/graphics/PlatformColorParser.cpp#L65)。装箱的 `0` 也是命中。 | 未命中时只换回退值，再改变主题并检查[失效](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/appearance/AppearanceModule.kt#L115)。[解析器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/platform/android/react/renderer/graphics/PlatformColorParser.cpp#L125)解析失败时保留初始颜色。 |


<a id="rn57"></a>

## RN57 · 同一主题切换高对比度

[`DynamicColorIOS`](https://reactnative.dev/docs/dynamiccolorios) 必须有 `light` 和 `dark`，可选 `highContrastLight` 和 `highContrastDark`。在[示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PlatformColor/PlatformColorExample.js#L399)中固定主题，仅改变对比度。对比省略、不透明与打包整数 `0` 覆盖。[该 iOS 提供者](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/platform/ios/react/renderer/graphics/HostPlatformColor.mm#L63)仅在高对比且整数值非零时选对应高对比覆盖。其余情况使用普通变体。与 RN56 及无障碍颜色滤镜分开。[通用 JS 分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/PlatformColorValueTypesIOS.js#L26)调用时抛出异常。检查构造参数前的平台条件，包括 [`Platform.select`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Platform.android.js#L73) 中立即求值的调用。

<a id="resume"></a>

## RN58 · 前台、焦点与过期状态

使用 [`AppState` 示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AppState/AppStateExample.js#L28)及[生命周期契约](https://reactnative.dev/docs/appstate)。比较冷启动、进入后台、暂停期间主题变化、回到前台与最后绘制。Android 还需检查活动状态未变时失焦与恢复。区分键盘和无障碍焦点。[初始回调](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/AppState/AppState.js#L91)检查是否有先前事件。[`useAppState`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/AppState/useAppState.js#L23)保留 `active`、`background`、`inactive` 和 `extension`，其余快照归为 `unknown`。缺失原生支持时可能[拒绝订阅](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/AppState/AppState.js#L129)。标注最后确认帧的时刻，有更新观测后才修改已保存卡片。
