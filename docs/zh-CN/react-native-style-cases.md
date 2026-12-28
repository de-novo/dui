[English](../en/react-native-style-cases.md) | 简体中文 | [한국어](../ko/react-native-style-cases.md)

# React Native 样式场景

[样式表](react-native-styles.md) · [入口条件](react-native-entry.md#inputs) · [观测与验证](react-native-ui.md#layers)

以下是 `0.89.1` 源码对照方案。分别记录输入、封装结果、原生值、布局和画面。[现有规则](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/inputs/react_native.rs#L7)接收事实，无法证明应用实际选择了什么。缺少观测时保持未验证（`unverified`）。

<a id="order"></a>

## RN06 · 添加、覆盖再移除一个值

1. 初始不透明度为 `0.8`，添加嵌套数组，含 false 项、null 项与不透明度 `0`。[展平](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/flattenStyle.js#L23)按顺序访问对象。预期为 `0`，交换两对象后为 `0.8`。检查后一对象是否替换整个 `shadowOffset`，包括缺少一个成员的情况。
2. 对比移除数组项与保留不透明度为 `undefined` 的对象。[组合](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/styles/composeStyles.js#L20)在一个输入为空时返回另一个输入。[属性更新路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/ReactFabricPublicInstance/ReactNativeAttributePayload.js#L274)可能将显式 `undefined` 作为清除操作，并[恢复数组中先前的值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/ReactFabricPublicInstance/ReactNativeAttributePayload.js#L360)。确认实际更新路径，比较首次挂载与更新。
3. 记录 [`enableNativeCSSParsing`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L28)。[JS 回退值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/featureflags/ReactNativeFeatureFlags.js#L417)与[原生默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L220)均为 `false`。156 个属性名称中，32 个随开关改变路径，122 个直接标记，`fontVariationSettings` 使用处理器，`shadowOffset` 比较尺寸。在可用的各路径上对照变换、颜色和字体变化，再比较原生值。

<a id="touch"></a>

## RN07 · 父子触摸目标

固定启用的父项、子项以及同时在两者内部的点。再取子项以外的一点。先只设[属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L555)，再只设[样式](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L889)。两者并存时记录实际原生生效值，不能仅由声明顺序决定。

| `pointerEvents` | 父项可选 | 子项可选 |
| --- | --- | --- |
| `auto` | 是 | 是 |
| `none` | 否 | 否 |
| `box-only` | 是 | 否 |
| `box-none` | 否 | 是 |

对照 [iOS 命中测试](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L944)和 [Android 目标条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/PointerEvents.kt#L39)，核对[事件分发](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/view/ReactViewGroup.kt#L292)。分别检查最终目标、传播、焦点和按下外观。即使画面相同，[视图扁平化判断](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L45)也可能改变宿主标识。


<a id="selection"></a>

## RN08 · 选择与悬停

设置 `selectable=false`，比较省略 [`userSelect`](https://reactnative.dev/docs/text-style-props#userselect)、`none`、`auto`、`text`、`contain` 与 `all`。[封装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L186)在省略时保留属性，将五个显式值依次[映射](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L560)为假、真、真、真、真。使用 `selectable=true` 与[嵌套文本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L269)重复。检查 [iOS 复制可用性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L429)和 [Android 设置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/ReactTextViewManager.kt#L322)。保存实际选区。布尔值无法确定选择是否受限或扩展。

对 [`cursor`](https://reactnative.dev/docs/view-style-props#cursor)，使用指针设备在圆角控件上比较 `auto` 与 `pointer`。[iOS 路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L1193)检查 SDK 可用性和 iOS 17 及以上版本。比较移动前后的悬停形状。仅触控观测与 Android 单列。将指针、候选目标和选区与文本插入光标分开记录。

<a id="values"></a>

## RN09 · 写法相近但结果不同的值

| 对照 | 预期传递 | 停止判断的条件 |
| --- | --- | --- |
| [字重](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L936) | 比较 `600`、`"600"`、`semibold` 和 `regular`。[文本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L191)将数字转为字符串。[Fabric 解析器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/conversions.h#L236)遇到无法识别的字符串回退到常规字重。 | 9 个未匹配名称不能凭拼写分配近似字重。检查实际字形、前进宽度和换行。 |
| `ImageStyle.resizeMode` | 用小型非对称图块对比 `repeat` 和 `cover`。检查 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L166) 和 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ImageResizeMode.kt#L69)。 | 单独的 `replacedContentFit` 无法表示平铺。保留缩放、重复起点、裁切和边缘图块。 |
| `direction=inherit`、`writingDirection=auto` | [显式跳过规则](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/resolution/bindings.rs#L160)可返回 `inert`。 | 观测父级方向、文本片段和最终物理边。跳过无法确定解析后的方向。 |

<a id="rtl"></a>

## RN10 · 逻辑边与物理边

先单设 `paddingLeft`，再加 `paddingStart` 并交换声明顺序。两个方向分别开关左右交换。先取不同值，再取相同值，最后移除优先级较高的输入。检查[映射](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/inputs/declarations/winners.rs#L22)和[优先级检查](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/tests/react_native_styles.rs#L220)。在 RTL 下，`paddingLeft` 的候选在交换开启时为 `paddingStart`，关闭时可能转到 `paddingEnd`。单列方向缺失。比较内部内容位置与各边计算宽度。
