[English](../en/react-native-popup.md) | 简体中文 | [한국어](../ko/react-native-popup.md)

# React Native Android 弹出菜单与回退行为

[UI 地图](react-native-ui.md) · [发布输入](react-native-companions.md) · [起始界面](react-native-starter.md) · [弹出菜单](react-native-popup.md)

使用 [`rntester://example/PopupMenuAndroidExample`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L24)。[应用](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PopupMenuAndroid/PopupMenuAndroidExample.js#L25)持有引用、初始为空的选择及 `5` 个标签。[居中容器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PopupMenuAndroid/PopupMenuAndroidExample.js#L54)内边距 `16`。[按钮](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PopupMenuAndroid/PopupMenuAndroidExample.js#L43)在引用存在时调用 `show()`。初始无选中文字。选择后在按钮上方插入文字，可能移动下次锚点。

<a id="host"></a>

## 宿主与事件持有者

1. 核对[工程发现](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/settings.gradle.kts#L42)、[应用链接](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/build.gradle.kts#L72)和[解析后的包列表](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/java/com/facebook/react/uiapp/RNTesterApplication.kt#L39)。用实际构建核对[包含生成代码标记](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/package.json#L51)、[CMake 路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/react-native.config.js#L15)、[原生目标](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/jni/CMakeLists.txt#L11)及[按需管理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/java/com/facebook/react/popupmenu/PopupMenuPackage.kt#L20)。配置本身不能确认安装。
2. [公共组件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.android.js#L33)接收 `menuItems`、`children`、`instanceRef`、`onSelectionChange` 和可选 `onDismiss`。[宿主规格](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroidNativeComponent.android.js#L22)扩展 `ViewProps`。可空列表、继承视图字段和直接事件名的范围与[实际转发字段](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.android.js#L70)不同。不可给公共封装随意增加继承字段。
3. [命令句柄](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.android.js#L62)要求有效原生引用。从 [`show`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroidNativeComponent.android.js#L34) 经[生成的代理](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/java/com/facebook/react/viewmanagers/AndroidPopupMenuManagerDelegate.java#L36)、[管理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/java/com/facebook/react/popupmenu/ReactPopupMenuManager.kt#L42)追到[首个子项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/java/com/facebook/react/popupmenu/ReactPopupMenuContainer.kt#L25)。[Android 弹出菜单](https://developer.android.com/reference/android/widget/PopupMenu)通常在空间足够时显示于其下，否则在上。分开记录弹出窗口和行内子项。

4. [项目设置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/java/com/facebook/react/popupmenu/ReactPopupMenuManager.kt#L33)提供列表。[容器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/java/com/facebook/react/popupmenu/ReactPopupMenuContainer.kt#L30)将索引赋给[菜单顺序](https://developer.android.com/reference/android/view/MenuItem#getOrder%28%29)，分发器存在时发送所选顺序。[Android 数据](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/java/com/facebook/react/popupmenu/PopupMenuSelectionEvent.kt#L21)写入 `target` 和 `item`。[规格](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroidNativeComponent.android.js#L16)声明 `Int32`，[生成事件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/jni/react/renderer/components/ReactPopupMenuAndroidSpecs/EventEmitters.cpp#L16)包含 `item`。[封装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.android.js#L49)仅向回调传数值。分别核对索引、标签和确切的列表版本。
5. [关闭](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/java/com/facebook/react/popupmenu/ReactPopupMenuContainer.kt#L44)有独立监听。[Kotlin](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/java/com/facebook/react/popupmenu/PopupMenuDismissEvent.kt#L18)给空值，[生成的 C++](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/jni/react/renderer/components/ReactPopupMenuAndroidSpecs/EventEmitters.cpp#L25)创建空载荷，[JS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.android.js#L55)不传参数。[两个注册名](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/src/main/java/com/facebook/react/popupmenu/ReactPopupMenuManager.kt#L56)独立。观察实际交付和顺序，包括点击导致关闭的情况。

<a id="rn125"></a>

## RN125 · 首尾项目

捕获初始未选、打开菜单、高亮项目、回调、窗口关闭、稳定后的[选择文案](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PopupMenuAndroid/PopupMenuAndroidExample.js#L37)及再次打开。检查位置 `0` 和 `4`。每次接受的操作应只选择一次目标项。核对[按钮角色](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L278)、菜单焦点进入、朗读顺序及焦点恢复。另记同时发生的关闭。

<a id="rn126"></a>

## RN126 · 取消与重新定位

已有选择后重开，分别用返回和点外部取消。确认仅关闭不会改变[持有者的值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PopupMenuAndroid/PopupMenuAndroidExample.js#L28)。靠近底边，用大字、深色和 RTL 重试。对比锚点边界、方向、边距、裁切、滚动范围、选择高亮、焦点及实际标签顺序。应用未提供菜单几何。

<a id="rn127"></a>

## RN127 · 锚点脱离或列表变化

另设组件检查无子项、多子项、空或重复标签、引用移除及打开中列表重排。[选择处理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PopupMenuAndroid/PopupMenuAndroidExample.js#L41)直接按索引读项。保留打开时和交付时的列表。旧索引、无锚点或无分发器时不得推断选择。观测前原生结果未知。

<a id="rn128"></a>

## RN128 · 非 Android 导入与宿主缺失

独立于 Android 路由检查[通用回退](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.js#L51)。它显示子项，并有[仅开发模式的对齐与宽 `1` 的红边](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.js#L29)，没有安装弹出菜单句柄。可见子项无法证明菜单出现。另测 Android 上管理器不可用的失败。模型审查区分源码、实际能力、持有者、锚点、选择、模态焦点与关闭。要求明确菜单不可用原因，做视觉判断前需独立系统证据。
