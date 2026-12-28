[English](../en/react-native-host.md) | 简体中文 | [한국어](../ko/react-native-host.md)

# 无模拟器时的 React Native 观测

[UI 地图](react-native-ui.md) · [构建输入](react-native-builds.md) · [当前 DUI](#dui) · [Fantom](#fantom) · [限制](#limits) · [宿主检查](react-native-host-cases.md)

**本次结论。** 保留原生源码发现作为回退。固定的官方源码提供了测试框架内部的无界面路径。尚未证明存在满足 [#1495](https://github.com/de-novo/dui/issues/1495) 并可运行所选应用已构建 UI 的通用宿主。保留 [#2241](https://github.com/de-novo/dui/issues/2241) 为开放状态。本次没有安装、构建、测试或运行应用、查看器与设备。

| 输入或工具 | 能确认 | 尚需独立证据 |
| --- | --- | --- |
| [Metro 和代码生成](react-native-builds.md) | 包、资源、接口声明及可关联来源 | 选定状态、布局、原生默认值及事件响应 |
| [JS 组件测试](https://reactnative.dev/docs/testing-overview) | JS 分支、传入属性及模拟事件 | 原生宿主行为、设备输入和文本布局 |
| [已记录 Yoga 宿主](react-native-layout-evidence.md) | 解析后视图的亚像素坐标 | 应用状态、文本、资源、点击判定和光栅化 |
| [Fantom](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/__docs__/README.md#L583) | 内部测试环境中选定的 React 与 Fabric 交互 | 普通应用加载、平台绘制、系统窗口、读屏和键盘 |
| [既有设备证据](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/docs/en/web-viewer.md#L228) | 已提供记录中的可见像素 | 来源关联、语义操作、状态标识及自动一致性判定 |

<a id="dui"></a>

## 当前 CLI 记录的内容

[`7c3829c69dc2043796b55a8575a5cc8eaf57e6bd`](https://github.com/de-novo/dui/commit/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd) 的 [`stacks.toml`](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/stacks.toml#L154) 将 `react-native` 标为 `experimental`，基准 `0.79.0`，与本次 SDK 检查的 `0.89.1` 不同。[所列样例](https://github.com/de-novo/dui/tree/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/fixtures/source-preview-native)包含 Android 与 iOS 源码预览及记录，在此路径缺少 RN 应用清单。[根脚本](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/package.json)没有定义所列的 `check:native-map`。将这些差异列为复核项，保持注册与支持状态不变。

1. [`dui map PATH`](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/docs/en/web-viewer.md#L224) 可收集 React Navigation 和 Expo Router 声明。在[未指定目标分支](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/screen_map.rs#L29)检查[配置排除条件与 `appRoot`](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_map.rs#L26)及包检测。[JS 适配器](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_map.rs#L122)使用[项目 TypeScript 语法 API](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/adapters/native-map/discover-js.mjs#L53)。显式 [`6.x` 兼容路径](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/adapters/typescript-compiler-discovery.mjs#L272)仅作语法证据。编译器类型事实仍要求 `7.0` 或更高版本。
2. 检查[发现与限制](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/adapters/native-map/discover-js.mjs#L1921)。[`graph.json` 和 `report.json`](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_map.rs#L256)包含 `native-source`、画面声明、关系与未解析原因。单元格列表初始为空。`dui open` 可显示源码卡片。空单元格无法证明应用空白或渲染成功。
3. 独立的 [`dui map attach SOURCE_RUN recordings.json` 路径](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/docs/en/web-viewer.md#L243)导入已有记录。先[检查快照和声明](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_capture.rs#L38)，再[检查各次捕获](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_capture.rs#L132)。新归档标为 [`unverified`](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_capture.rs#L199)。导入像素、Yoga 记录及设备观测分别存证。


<a id="fantom"></a>

## 内部无界面测试路径

上游[私有包](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/package.json#L2)的支持范围是[框架内部测试](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/__docs__/README.md#L597)。[执行器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/runner/runner.js#L364)为 `android` 构建测试入口，并将 JS 或字节码与开关传给测试程序。[宿主系统](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/runner/getHostPlatform.js#L17)与打包目标相互独立。仅在 macOS 运行并不会自动选择 iOS 的 JS 路径。不能推断可在这里执行任意已安装的移动构建。

| 边界 | 固定版本中可见能力 | 保留未解项 |
| --- | --- | --- |
| [根](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/index.js#L43) | 默认 `390 × 844`，像素比 `3`，字体比例 `1`。[偏移](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/index.js#L124)默认为 `0`。 | 另一个根可能改变[全局尺寸](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/index.js#L83)。检查活动表面，销毁时复核恢复。 |
| [表面](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/TesterAppDelegate.cpp#L276) | 初始固定尺寸、从左向右约束、比例、字体倍率和偏移。[`StubViewTree`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/TesterAppDelegate.cpp#L299)接收根。 | [约束更新](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/TesterAppDelegate.cpp#L308)构建只指定点比例的新上下文。复核[字体和偏移默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/core/LayoutContext.h#L57)与显式子树方向。 |
| [渲染](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/index.js#L161) | 在 `runTask` 内渲染。检查文档、挂载日志与[渲染输出](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/getFantomRenderedOutput.js#L120)。默认排除根与布局度量。 | [属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/render/RenderOutput.cpp#L47)和[布局度量](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/render/RenderOutput.cpp#L68)依赖 `RN_DEBUG_STRING_CONVERTIBLE`。空对象无法证明组件没有属性。 |
| [文本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/render/RenderOutput.cpp#L53) | 段落可暴露带属性内容。测试程序[包含文本管理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/CMakeLists.txt#L114)。 | Android 外，[选择器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/cmake-utils/internal/react-native-platform-selector.cmake#L17)使用 [C++ 路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/textlayoutmanager/CMakeLists.txt#L12)。其[测量](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/textlayoutmanager/platform/cxx/react/renderer/textlayoutmanager/TextLayoutManager.cpp#L16)返回约束最小尺寸与零尺寸附件。字形度量与换行需要独立证据。 |
| [事件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/index.js#L532) | 将给定事件排队或分发，请求[滚动](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/index.js#L628)或[改变模态尺寸](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/index.js#L702)。查看原生命令和响应顺序。 | 触摸目标判定、输入法组合、读屏操作及模态实际显示需独立观测。 |
| [图片](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/FantomImageLoader.cpp#L28) | 加载器可按 URI 返回指定尺寸或错误。没有条目时返回零尺寸和错误。 | 字节、解码、密度选择、裁剪、色彩管理及显示像素需单独取证。 |


<a id="limits"></a>

## 执行与隔离审查

- 分别检查[定时器注册表](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/FantomTimerRegistry.cpp#L38)、[模拟定时器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/TimerMock.js#L60)、[动画帧](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/index.js#L297)和[高分辨率时钟](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/HighResTimeStampMock.js#L51)。[原生时钟替换](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/NativeFantom.cpp#L275)依赖构建开关。记录时间原点、帧序、任务处理及随机种子。全部时钟覆盖与设种随机性仍未验证。
- 测试中的 [HTTP](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/stubs/StubHttpClient.h#L35) 与 [WebSocket](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/stubs/StubWebSocketClient.h#L27) 替身无法证明整个进程隔离。将未完成请求和取消与空响应成功分开记录。要求独立证明[整个执行](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/tester/src/TesterAppDelegate.cpp#L93)期间无网络访问。
- [进程启动](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/runner/utils.js#L195)和[堆诊断](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/private/react-native-fantom/src/index.js#L753)仍无法验证强制内存上限及全程时限。独立监督方需限制启动、JS、原生分配、事件处理和销毁，包括取消过期任务。失败时保留标明来源的静态证据。

重新评估时须有获准的真实应用入口及匹配构建产物、受支持的原生模块、固定输入、可重复的几何数据、事件与状态轨迹及带版本的模型对照。仅在明确授权的验证路径中对比独立设备记录。缺失事实保留 `unverified`，无法绘制时记录 `unrenderable` 及原因，不支持的项目排除在分母外。参见[反例](react-native-host-cases.md)。
