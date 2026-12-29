[English](../en/react-native-app-roots.md) | 简体中文 | [한국어](../ko/react-native-app-roots.md)

# iOS 上的 React Native 子视图与嵌套应用根视图

[UI 地图](react-native-ui.md) · [应用视图与标签](react-native-app-views.md) · [控件与命令](react-native-app-controls.md) · [子视图与嵌套根视图](react-native-app-roots.md)

[示例目录](../evidence/react-native/0.89.1/catalog/examples.tsv)中这些 iOS 模块包含一个命名的子视图插入示例与两个未命名的嵌套根视图示例。前者有[功能流程](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/fabric-interop-add-children.yml#L7)。三例在该索引中均无截图 ID。保留应用、表面、父级、局部边框、窗口变换、缩放及事件次序。以下是预测与检查方法。未运行应用。

<a id="rn137"></a>

## RN137 · 将插入结果与普通视图比较

1. 从 [`FabricInteropLayer/add-children`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/fabric-interop-add-children.yml#L9) 跟踪到[原生管理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/NativeComponentExample/ios/RCTInteropTestViewManager.m#L13)。在同帧比较[自定义和普通容器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/FabricInteropLayer/FabricInteropLayer.js#L93)。初始 `5` 个方块中，仅自定义视图设置 `marker_0` 至 `marker_4` 标识。[添加一个](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/FabricInteropLayer/FabricInteropLayer.js#L70)时追加的值是 `6`，索引为 `5`。[预期 ID](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/fabric-interop-add-children.yml#L25) 是 `marker_5`。同时核对子视图数量、次序与实际父级。
2. 在[边界 `300×200`、子项 `50×50`、间隔 `10`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/FabricInteropLayer/FabricInteropLayer.js#L134)下验证纵向换列。若内容尺寸成立，`3` 个子项需要高度 `170`，`4` 个需要 `230`。在横向边界测试 `15` 与 `16` 项。测量裁剪或溢出的像素、无障碍遍历与点击。切换主题和 RTL，再增大分区文字。黄、蓝声明保持固定。核对标题与两个父级各自的原点。

<a id="factory"></a>

## 识别每个嵌入表面

核对[两个 JS 入口](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterApp.ios.js#L21)、[目标内的原生源码](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterPods.xcodeproj/project.pbxproj#L603)和[工厂注入](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/SceneDelegate.mm#L107)。尽管示例转换为 `RCTRootView`，[该工厂](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/AppDelegate/RCTRootViewFactory.mm#L157)创建 `RCTFabricSurface` 并返回 `RCTSurfaceHostingProxyRootView`。确认实际调用的工厂。[两个声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/RCTRootView/RCTRootViewIOSExample.js#L26)在渲染时请求组件并附带错误文字子项。仅凭源码无法确定可见的回退内容。
<a id="rn138"></a>

## RN138 · 原生按钮改变内部背景

[外层边界 `280×140`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/RCTRootView/RCTRootViewIOSExample.js#L77)时，[布局推算](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/UpdatePropertiesExampleView.mm#L76)根高度 `80`、间隔 `20`、原生按钮高 `40` 且 `y=100`。记录[初始 `beige`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/UpdatePropertiesExampleView.mm#L58)、[内部松手](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/UpdatePropertiesExampleView.mm#L87)后 `purple`、取消和再次有效点击恢复 `beige`。从 [`appProperties`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Base/Surface/SurfaceHostingView/RCTSurfaceHostingProxyRootView.mm#L97) 跟踪到[表面](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Surface/RCTFabricSurface.mm#L211)与[居中 JS 子项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/SetPropertiesExample/SetPropertiesExampleApp.js#L19)。核对根标识稳定、子项像素变化、相邻按钮不变，单独检查焦点和对比度。

<a id="rn139"></a>

## RN139 · 固有尺寸回传

[高度可变](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/FlexibleSizeExampleView.mm#L62)映射为[宽度固定、高度未指定](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Base/Surface/SurfaceHostingView/RCTSurfaceHostingProxyRootView.mm#L27)。[原生布局](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/FlexibleSizeExampleView.mm#L83)给状态视图预留 `60`，间隔 `10`。[初始开关](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/RootViewSizeFlexibilityExample/RootViewSizeFlexibilityExampleApp.js#L22)为假。点击两次，将[声明高度 `40 → 60 → 40`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/RootViewSizeFlexibilityExample/RootViewSizeFlexibilityExampleApp.js#L49)与实际弹性布局、文字测量和[委托回调](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Base/Surface/SurfaceHostingView/RCTSurfaceHostingProxyRootView.mm#L138)分别核对。[首次回调](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/FlexibleSizeExampleView.mm#L102)报告出现，后续回调以整数显示尺寸。保存原始边框。检查大字裁剪、焦点次序与离开模块后的迟到回调。

后续独立检查中对每个根分别移除管理器、工厂或 JS 注册。保留[源码回退](react-native-screen-cases.md)，标识缺失服务，子表面保持 `unverified`。仅确认绘制失败后记录带原因的 `unrenderable`。默认背景或报告事件本身均无法验证子表面。
