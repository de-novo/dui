[English](../en/react-native-input-cases.md) | 简体中文 | [한국어](../ko/react-native-input-cases.md)

# 从 React Native 声明输入到可见结果的核对

[UI 地图](react-native-ui.md) · [宿主输入](react-native-host-inputs.md) · [视图配置](react-native-view-config.md) · [界面核对](react-native-input-cases.md)

每组固定项目、平台构建、界面和本地数据。分别记录每次变更的包装层输出、[选定宿主](react-native-views.md)、[属性和事件路径](react-native-view-config.md)、原生写入、模型字段和独立帧。以下为核对提案，实际结果均为 `unverified`。

<a id="rn140"></a>

## RN140 · 一次编辑与两个公开回调

在 Android [`TextInput`](https://reactnative.dev/docs/textinput#onchangetext) 中修改一个字符、选中它，再拒绝下一次编辑。[宿主类型](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/AndroidTextInputNativeComponent.js#L392)列有 `onChangeText`。[基础监听器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.android.js#L27)处理 `onChange`。[JS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L393) 可从一次事件调用两者。按源事件与目标统计编辑。跟踪旧文本、选区、[命令中的事件计数](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L224)与最终光标。回调卸载输入框时，先核对中止条件再判断后续写入。

<a id="rn141"></a>

## RN141 · iOS 输入框中的链接

将[单行和多行](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L560)分别与可编辑和只读交叉。[公开规则](https://reactnative.dev/docs/textinput#datadetectortypes)适用于多行只读内容。固定本地文本，比较 `none`、`link`、包含两者的数组和 `all`。不需要外部跳转。记录可见范围、无障碍操作和选区。因 [`dataDetectorTypes`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTMultilineTextInputNativeComponent.js#L30)，局部静态属性数从 `64` 增至 `65`。

[注释](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.flow.js#L279)列出 `6` 项。[类型](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.flow.js#L142)含 `9` 项，增加 `trackingNumber`、`flightNumber` 和 `lookupSuggestion`。[写入处](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L234)检查多行与向量变化。[转换](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputUtils.mm#L283)从空掩码累加 `8` 个映射名称。此时 `none` 不增加位，也不会清除同一向量的 `link`。核对实际到达的向量，包括只改变行模式的情况。
<a id="rn142"></a>

## RN142 · 图片子项与加载提示

从[公开排除](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L324)追踪 `children` 到[后续视图展开](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageViewNativeComponent.js#L30)。`RCTImageView` 的 `128` 次变化包含移除与重新引入。使用有效本地资源时，常规 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.ios.js#L183) 和 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L185) 包装组件拒绝非空子项。在相同边界下对比[背景图片和同级内容](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageBackground.js#L112)，检查裁剪、层叠顺序与朗读名称。

比较进度标签仅启用 `onProgress` 与同时启用 `onLoad` 的情况。[Android 注册](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageViewNativeComponent.js#L68)存在。[包装组件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L238)在有开始、加载、结束或错误监听器时设置 `shouldNotifyLoadEvents`。从[管理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageManager.kt#L262)跟踪到[监听器创建](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageView.kt#L131)。记录是否真正收到进度事件，尤其是缓存文件。单独跟踪 [iOS 部分加载](https://reactnative.dev/docs/image#onpartialload)。

<a id="rn143"></a>

## RN143 · 局部事件列表为空的水平滚动

切换[轴与内容宿主](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1786)。[Android 水平配置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/AndroidHorizontalScrollViewNativeComponent.js#L18)的局部事件表为空。[基础事件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.android.js#L174)包含拖动、惯性与滚动。比较立即停止的拖动和快速滑动。只启用[惯性监听器](https://reactnative.dev/docs/scrollview#onmomentumscrollbegin)再移除。检查 [`sendMomentumEvents` 与吸顶标题的事件间隔](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1937)、实际偏移、标题位置与最后可见项。无需每次拖动都触发惯性事件。

<a id="rn144"></a>

## RN144 · 段落与嵌套文本

比较父段落、内部可按文字片段和可选择段落。[主段落配置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L32)有 `19` 个属性和 [`onTextLayout`](https://reactnative.dev/docs/text#ontextlayout)。[虚拟文字配置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L62)有 `3` 个属性，没有局部布局事件。核对[回退选择](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L88)，增大字体触发换行后恢复。记录报告目标、行度量、点击范围与选区。同一段落含多个样式片段也只计一次。
<a id="rn145"></a>

## RN145 · 名为 `on` 的状态

[Android `Switch`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L241)由实际禁用状态决定 `enabled`，由严格等于真决定 `on`。[规范](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/switch/specs/AndroidSwitchNativeComponent.js#L33)还有 `value` 和 `onChange`。这两者中只有后者是监听器。在无障碍禁用、显式覆盖、拒绝修改和切换轨道颜色下重复[受控开关步骤](react-native-screen-cases.md)。核对实际选定的控件和校正命令后再记录可见变化。

<a id="rn146"></a>

## RN146 · 进度与被忽略的输入

在水平确定型进度条上比较 `0`、`0.5009` 和 `1`。[Android 进行缩放和截断](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ProgressBarContainerView.kt#L42)，按 [`1000`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ProgressBarContainerView.kt#L82) 得到请求值 `0,500,1000`。关闭再开启 `animating` 时核对实际轨道长度、无障碍值和布局。[`styleAttr`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ReactProgressBarViewManager.kt#L54)选择样式。[`typeAttr`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ReactProgressBarViewManager.kt#L83)在此设置函数为空。只有生成属性无法证明新样式。恢复初始属性，与全新挂载比较并记录意外差异。
