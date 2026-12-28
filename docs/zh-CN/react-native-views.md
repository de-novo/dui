[English](../en/react-native-views.md) | 简体中文 | [한국어](../ko/react-native-views.md)

# React Native 组件与移动端视图

[UI 地图](react-native-ui.md) · [查找组件](#cases) · [证据](#ledger) · [名称](#names) · [限制](#limits)

从 [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/SafeAreaView/SafeAreaView.js#L30) 入手。Android 注册了[管理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/shell/MainReactPackage.kt#L151)和[描述符](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/jni/react/newarchdefaults/CoreComponentsRegistry.cpp#L66)，但公开包装组件在该平台选择 `View`。只按注册表推断会给画面加上没有依据的安全区内边距。先跟踪所选分支，再独立比较实际挂载结果。

<a id="cases"></a>

## 按入口查找画面变化

32 个[入口](react-native-props.md#inputs)各有 iOS 与 Android 两行，包括空返回、系统效果及调用者指定子节点的情况。从案例进入[两个分支](../evidence/react-native/0.89.1/native/branches.tsv)。案例数量不能用作支持率。

| 案例 | 入口 |
| --- | --- |
| [RN01](react-native-entry.md#button) | `Button` |
| [RN03](react-native-prop-cases.md#progress) | `ProgressBarAndroid` |
| [RN04](react-native-prop-cases.md#presence) | `FlatList` |
| [RN11](react-native-value-cases.md#modal) | `Modal` |
| [RN12](react-native-value-cases.md#press) | `Pressable` |
| [RN16](react-native-value-cases.md#spin) | `ActivityIndicator` |
| [RN17](react-native-event-cases.md#switch) | `Switch` |
| [RN18](react-native-event-cases.md#edit) | `TextInput` |
| [RN21](react-native-event-cases.md#window) | `VirtualizedList` |
| [RN31](react-native-view-cases.md#view) | `unstable_NativeView`, `View` |
| [RN32](react-native-view-cases.md#text) | `unstable_NativeText`, `Text` |
| [RN33](react-native-view-cases.md#touch) | `TouchableHighlight`, `TouchableNativeFeedback`, `TouchableOpacity`, `TouchableWithoutFeedback` |
| [RN34](react-native-view-cases.md#drawer) | `DrawerLayoutAndroid` |
| [RN35](react-native-window-cases.md#keyboard) | `KeyboardAvoidingView` |
| [RN36](react-native-window-cases.md#inset) | `InputAccessoryView`, `SafeAreaView` |
| [RN37](react-native-window-cases.md#bar) | `StatusBar` |
| [RN38](react-native-window-cases.md#scroll) | `RefreshControl`, `ScrollView` |
| [RN39](react-native-collection-cases.md#section) | `SectionList`, `VirtualizedSectionList` |
| [RN40](react-native-collection-cases.md#rules) | `experimental_LayoutConformance` |
| [RN41](react-native-collection-cases.md#virtual) | `unstable_VirtualView` |
| [RN42](react-native-collection-cases.md#collection) | `unstable_VirtualColumn`, `unstable_VirtualRow` |
| [RN43](react-native-collection-cases.md#image) | `Image`, `ImageBackground` |

<a id="ledger"></a>

## 证据查阅顺序

使用 `0.89.1` 的[固定包和版本](react-native-entry.md#inputs)。位置采用相同的 `rn/`、`lists/` 根路径。TSV 单元格内用 `|` 分隔候选项或位置。`-` 表示在该列的搜索范围内没有找到。

| 证据 | 单位 | 读法 |
| --- | --- | --- |
| [分支](../evidence/react-native/0.89.1/native/branches.tsv) | 64 | 用 `entry`、`platform` 连接首个文件。`bindings` 列出不同条件下的主要宿主候选项，排除可选装饰、调试层、列表项内容和任意子节点。按位置对应 `descriptors`。 |
| [组合](../evidence/react-native/0.89.1/native/positions.tsv) | 123 | 检查 35 个入口文件和 11 个相关文件。113 个开始标签、7 处克隆、2 处集合工厂、1 处动画工厂。顺序读取具名属性与 68 处展开。在调用点解析各个 `...`。 |
| [具名绑定](../evidence/react-native/0.89.1/native/bindings.tsv) | 28 | 15 个代码生成声明、10 处注册表调用、3 个直接类声明。两端共有 10 个名称，仅 iOS 有 8 个，仅 Android 有 7 个，另有 3 个在主要路径之外。 |
| [iOS](../evidence/react-native/0.89.1/native/ios.tsv) | 21 | 开源插件中有 15 项，工厂注册 3 项，布局描述符 1 项，附加文本描述符 2 项。`Paragraph` 出现在两个层次。 |
| [Android 描述符](../evidence/react-native/0.89.1/native/core.tsv) · [管理器](../evidence/react-native/0.89.1/native/android.tsv) | 20 · 18 | 默认 JNI 提供者与主包管理器使用不同的键。核对即时注册与延迟注册的 16 个管理器名称。保留滚动及文本两处开关分支。 |
| [命令](../evidence/react-native/0.89.1/native/commands.tsv) | 27 | 12 个列表含 18 个名称，共 56 个参数位置，包含接收方引用。按文件和签名连接。同名命令可以指向不同的输入或刷新宿主。 |


<a id="names"></a>

## 跟踪名称变化

1. 在两份[语法输入](react-native-entry.md#inputs)的 653 个 `.js` 文件中查找拼写为 `codegenNativeComponent`、`NativeComponentRegistry.get`、`createReactNativeComponentClass`、`requireNativeComponent`、`codegenNativeCommands` 的直接调用。42 处中有 12 处提供命令列表，2 处通过[组件生成](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/codegenNativeComponent.js#L73)和[类创建](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/requireNativeComponent.js#L32)转发动态名称。记录其余字面量。别名、项目依赖及注入注册需要另查。
2. 对照 `declared` 和 `viewConfigName`。[`Switch`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/switch/specs/SwitchNativeComponent.js#L61) 指定 `RCTSwitch`，[`InputAccessory`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/inputaccessoryview/specs/RCTInputAccessoryViewNativeComponent.js#L22) 指定 `RCTInputAccessoryView`。检查[生成过程](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L442)及实际[配置提供者](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/NativeComponentRegistry.js#L51)。静态配置、原生查询和配置验证各有选择。记录构建路径及开关。
3. 移除 `RCT` 前缀后[映射名称](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/componentregistry/componentNameByReactViewName.cpp#L18)。iOS 的两个文本输入名称汇入 `TextInput`。`RCTText` 变为 `Paragraph`，`RCTVirtualText` 变为 `Text`。同时检查 [iOS 插件选择](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/RCTFabricComponentsPlugins.mm#L19)及[直接注册](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewFactory.mm#L97)。描述符可能只提供布局或行内文本段，无需独立原生视图。
4. Android 上对照[查询表](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/fabric/mounting/mountitems/FabricNameComponentMapping.kt#L15)与[挂载决策](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/jni/react/fabric/FabricMountingManager.cpp#L294)。水平滚动的候选列采用通常的行布局。即使声明纵向滚动也应复核最终[排列方向](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/platform/android/react/renderer/components/view/HostPlatformViewProps.cpp#L128)。记录[管理器条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/shell/MainReactPackage.kt#L144)及实际加载的包。

<a id="limits"></a>

## 判定边界

即使主要路径未选用 `RCTTextEffect`、`DebuggingOverlay` 和 `UnimplementedNativeView`，也保留这些搜索结果。[RN34](react-native-view-cases.md#drawer) 的替代路径使用 JS 包装组件。主要候选描述符中仅 `VirtualViewExperimental` 在两组注册中都未找到。按 [RN41](react-native-collection-cases.md#virtual) 检查运行时配置。名称相符无法证明构建后的应用已注册或显示该节点。

按[渲染、提交与挂载](https://reactnative.dev/architecture/render-pipeline)和[视图扁平化](https://reactnative.dev/architecture/view-flattening)追踪。转换时保留源节点标识、选用属性及源码范围。另记观测到的视图标识、父节点、边框、裁剪、无障碍目标及事件。仅在状态匹配时对照[两个查看器](react-native-ui.md#layers)。本次没有运行应用或查看器。原生结果与查看器比较均为 `unverified`。
