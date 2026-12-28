[English](../en/react-native-view-cases.md) | 简体中文 | [한국어](../ko/react-native-view-cases.md)

# React Native 视图标识与触摸目标

[组件路径](react-native-views.md#cases) · [视图](#view) · [文本](#text) · [触摸](#touch) · [抽屉](#drawer)

在 iOS 和 Android 使用[相同输入](react-native-views.md#ledger)。检查方案来自 `0.89.1` 源码。每一步仅改变指定值，固定路由、方向、数据、时钟、字体和像素比。恢复初始值后再次比较。观测均为 `unverified`。

<a id="view"></a>

## RN31 · 标签外围有几个框

用无其他装饰的 [`View`](https://reactnative.dev/docs/view) 包裹标签，内边距为 `8`。记录源节点、影子树边界、实际父节点和标签起点。每行只改一个输入。扁平化后布局偏移可能依然存在。包装层没有对应原生视图时也要保留标签的实测起点。

| 变更 | 源码预测 | 单独观测 |
| --- | --- | --- |
| [`collapsable=false`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L44) | 包装层形成层叠上下文。 | 比较原生标识及标签位置是否保持。 |
| [`testID`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L65) | 非空值影响 `FormsView`。 | 先查看加入测试标识前的原始结果。探测本身可能改变被测层级。 |
| [`id` 和 `nativeID`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L91) | 已定义的 `id` 覆盖 `nativeID`。非空原生标识影响层叠上下文。 | 换成空字符串，再去掉覆盖。每次都确认无障碍目标。 |
| [`collapsableChildren=false`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L84) | 改变父层对子节点的特征设置。 | 再加一层包装，区分子节点与孙节点。 |

仅用接受的属性改为 [`unstable_NativeView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewNativeComponent.js#L19) 重复。跟踪跳过公开包装组件后缺失的[无障碍状态与文本祖先处理](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L107)。确认调用者直接提供了哪些原生字段。单独保留预览路径。

<a id="text"></a>

## RN32 · 句中的链接词

1. 给段落中的一个词再包一层 [`Text`](https://reactnative.dev/docs/text)。存在[文本祖先](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L269)时选择 `NativeVirtualText`，并按需包装按压处理。[旧配置检查](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L88)可能回退到 `NativeText`。添加 `onPress` 前后记录文本段、换行、基线、无障碍顺序和点击范围。
2. 切换外层文本的 `selectable`。启用 `enablePreparedTextLayout` 时，[选择分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L304)使用 [`RCTSelectableText`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L98)。本版[默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L228)为 `true`。如有相应构建变体，对比两种设置。分别复查 [`userSelect`](react-native-style-cases.md) 和[可按压路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L545)。
3. 将直接使用 [`unstable_NativeText`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L81) 的结果与顶层结果对照。检查[附加描述符](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L120)及行内内容。若观测到同一段落中的多个属性区间则原样保留。放大字体直至链接跨行，核对两处触摸区域。


<a id="touch"></a>

## RN33 · 用四种方式按压同一子节点

放置一个有标签和不透明背景的 `View` 子节点。每个控件使用相同的计数 `onPress`。按[同一延迟顺序](react-native-value-cases.md#press)比较静止、按下、释放、拖出和取消。记录目标、变化图层及最终次数。

| 控件 | 按压检查 | 变更检查 |
| --- | --- | --- |
| [`TouchableHighlight`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L163) | 省略颜色时底色为黑，活动子节点的不透明度默认为 `0.85`。 | 对比外层背景和[克隆子节点](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L290)。`Fragment` 跳过样式克隆。检查包装层大小。 |
| [`TouchableOpacity`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableOpacity.js#L137) | 获得响应权时按下请求 `0` ms，另一条路径请求 `150` ms。释放请求 `250` ms。 | [动画包装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableOpacity.js#L159)的默认目标为 `0.2`。将样式不透明度设为 `0.6`，检查恢复目标。分开记录请求时长与实测帧。 |
| [`TouchableNativeFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L312) | 克隆唯一的子节点。Android 可更新触点和按下状态。 | 用 `useForeground` 切换[背景与前景](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L374)，比较反馈是否被遮挡。iOS 上该辅助函数返回 `null`。另测处理程序。 |
| [`TouchableWithoutFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L228) | 通过克隆向子节点[传递属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L278)。 | 插入丢弃响应属性的中间组件，检查按压及无障碍名称丢失。用两个同级子节点测试唯一元素检查。 |

<a id="drawer"></a>

## RN34 · 打开导航抽屉

正文与导航使用不同标签。Android 的[两层容器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L67)先放正文，再放面板。[管理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/drawer/ReactDrawerLayoutManager.kt#L200)接受索引 `0`、`1`，拒绝第三个直接子节点。密度 `2` 时宽度 `100.25` 在[取整](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/drawer/ReactDrawerLayoutManager.kt#L114)前为 `200.5`，此次转换得到 `201` px。单独比较最终约束后的宽度。

在已连接的引用上发出 [`openDrawer` 和 `closeDrawer`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L167)。比较命令时间、滑动位置及[打开或关闭事件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L136)。确认面板 `pointerEvents` 在 `none` 与 `auto` 之间切换的时刻。显示键盘后拖到中途并取消。将 `keyboardDismissMode` 设为 `on-drag` 后重复，分开记录焦点与键盘关闭。

iOS [替代路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidFallback.js#L31)通过[普通视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/UnimplementedViews/UnimplementedView.js#L27)传递子节点。该分支不执行导航渲染函数，打开与关闭均抛出异常。将开发版边框与发布版及[进度条替代路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.js#L42)比较。把此结果与缺少观测证据区分开。
