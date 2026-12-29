[English](../en/react-native-metrics.md) | 简体中文 | [한국어](../ko/react-native-metrics.md)

# React Native 视口、字体倍率与方向

[环境](react-native-environment.md) · [窗口](#window) · [字体倍率](#scale) · [方向](#direction) · [几何证据](react-native-layout-evidence.md)

区分[平台](https://reactnative.dev/docs/platform)、系统版本与 SDK。[iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Platform.ios.js#L80) 和 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Platform.android.js#L73) 依次选择平台键、`native`、`default`。存在且值为 `undefined` 的键先于下一回退。不从分析宿主推断目标。以下均为源码预测，保持 `unverified`。

<a id="window"></a>

## RN59 · 哪个窗口发生变化

| 边界 | 读取 | 复用几何前检查 |
| --- | --- | --- |
| [`Dimensions`](https://reactnative.dev/docs/dimensions) | [物理字段](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Dimensions.js#L68)优先。宽高分别除以各自倍率。单独保留 `fontScale`。缺少屏幕度量时回退到窗口。 | 区分 `window` 和 `screen`。检查初始化及之后的 `change`。缓存常量可能过期。未知键被拒绝。 |
| [`useWindowDimensions`](https://reactnative.dev/docs/usewindowdimensions) | [首次读取与订阅后复核](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/useWindowDimensions.js#L24)。检查宽、高、倍率或字体倍率变化。 | 只改变屏幕度量再试。在[示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Dimensions/DimensionsExample.js#L21)中比较直接读取和实时订阅。 |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTDeviceInfo.mm#L180) | 主窗口边界、相关屏幕或首屏。没有主窗口时用屏幕尺寸。 | 检查分屏与旋转。缺少无障碍管理器时[从 `1.0` 开始](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTDeviceInfo.mm#L228)。初始化后重查。 |
| [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/deviceinfo/DeviceInfoModule.kt#L41) | 沉浸式边到边使用当前边界，否则减去可用的系统栏及挖孔边距。无活动、该分支无边距或窗口 API 不可用时保留资源度量。 | 单列键盘遮挡。检查[恢复时字号变化](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/deviceinfo/DeviceInfoModule.kt#L119)。避免重复扣除系统边距。 |

<a id="rn60"></a>

## RN60 · 实际画面的高度阈值

同一 RNTester 模块使用逻辑窗口高度 `599`、`600`、`601`。各[高度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L111)与 [`hadDeepLink`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L302) 假和真组合。仅 `599` 且为真时请求隐藏应用导航。检查标题与 [iOS 标签隐藏及内容边距](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L335)或 [Android 底部导航](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L373)。单独记录系统栏是否可见。恢复尺寸后核对焦点、选择与保存状态。

<a id="scale"></a>

## RN61 · 小数尺寸与密度

对照 [`PixelRatio`](https://reactnative.dev/docs/pixelratio) 与[示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PixelRatio/PixelRatioExample.js#L24)。[窗口倍率](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/PixelRatio.js#L87)决定物理像素。`getFontScale()` 在字体倍率为假值时回退到窗口倍率。倍率 `3` 下逻辑 `8.5` 在舍入前为 `25.5`，资源像素为 `26`，最近的逻辑尺寸为 `26 / 3`。检查相邻子项、负偏移与正好半像素。避免各级父偏移单独舍入或对布局框乘字体倍率。保留源浮点数、相对根边界及设备像素。


<a id="rn62"></a>

## RN62 · 字体缩放、继承与上限

[文本选项](https://reactnative.dev/docs/text)及[声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextProps.js#L190)区分继承 `maxFontSizeMultiplier`、`0` 无上限及 `>= 1` 设置上限。比较 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Text/TextExample.ios.js#L1253) 与 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Text/TextExample.android.js#L516) 的同一嵌套标签。先默认开启缩放，再在父项关闭。开启时比较省略、`0`、`1`、`1.5` 与契约外的 `0.5`。记录父值、显式子值、有效倍率、最终字体、基线、行范围、裁剪和点击区域。不能把被接受的契约外输入提升为规范值。

- 此 iOS 管理器的 [`12` 个默认类别倍率](../evidence/react-native/0.89.1/environment/type-scale.tsv)为 `0.823` 到 `3.571`。[缺失或非正值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAccessibilityManager.mm#L296)回退到 `1.0`。检查应用覆盖。[Fabric 路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/textlayoutmanager/platform/ios/react/renderer/textlayoutmanager/RCTAttributedTextUtils.mm#L120)可在限幅前通过 `UIFontMetrics` 和 `dynamicTypeRamp` 重算。禁用缩放时采用 `1.0`。仅凭此表无法预测换行。
- Android [文本属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextAttributeProps.kt#L193)转换后对字号向上取整。[缩放路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/PixelUtil.kt#L38)将 SP 转换交给 `TypedValue.applyDimension`。上限至少为 `1` 时，以请求尺寸、密度与上限的乘积限制转换值。关闭后使用 DIP。单独核对字间距与行高。

<a id="direction"></a>

## RN63 · 书写方向与系统边缘

使用 [`I18nManager`](https://reactnative.dev/docs/i18nmanager) 与 [RTL 示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/RTL/RTLExample.js#L241)。区分语言、支持的本地化、强制、允许、左右互换、子树方向与文本方向。[管理器缺失时 JS 默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/I18nManager.js#L24)为 `isRTL=false` 和 `doLeftAndRightSwapInRTL=true`。分别记录持久请求与下次启动。[iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Modules/RCTI18nUtil.m#L32)检查强制或允许的应用语言方向。[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/i18nmanager/I18nUtil.kt#L23)即使强制也要求应用支持 RTL。检查不同的起始和左边距、混排数字与方向图标，防止重复镜像。

[`useVerticalBarEdgeIOS`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/useVerticalBarEdgeIOS.js#L21)读取缓存并在 iOS 上订阅。[原生条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTStatusBarManager.mm#L23)要求构建 SDK 与运行环境均可用 `27.1`。核对 [`leading`、`trailing`、`null`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L475) 在[示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/StatusBar/StatusBarExample.js#L287)中的行为。另一平台返回 `null`。边缘值不提供边距宽度，需实测边界。
