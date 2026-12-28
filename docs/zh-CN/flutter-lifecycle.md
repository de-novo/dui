[English](../en/flutter-lifecycle.md) | 简体中文 | [한국어](../ko/flutter-lifecycle.md)

# Flutter 应用生命周期、帧传递与重载

[状态索引](flutter-state-index.md) · [状态寿命](flutter-identity.md) · [恢复](flutter-restoration.md) · [场景](flutter-lifecycle-scenarios.md)

[固定 SDK](flutter-declarations.md) 区分应用状态、活动路由、窗口焦点、输入焦点、组件寿命及帧传递。进程可能无最终回调即消失。分别观测平台消息、绑定转换、监听事件及实际帧。注入生命周期消息的宿主只能验证注入点之后的路径。

## 平台信号

| 来源 | 边界 |
| --- | --- |
| [Android 委托](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterActivityAndFragmentDelegate.java#L580) · [`LifecycleChannel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/systemchannels/LifecycleChannel.java#L69) | 启用分发生命周期后，活动恢复、暂停、停止及分离可分别产生 `resumed`、`inactive`、`paused` 及 `detached`。活动已恢复时，[窗口焦点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterActivityAndFragmentDelegate.java#L1020) 可让输出在 `resumed` 与 `inactive` 间变化。通道抑制重复输出。 |
| [iOS 视图](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterViewController.mm#L856) · [场景](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterViewController.mm#L1017) | 视图控制器可报告出现与消失，场景事件覆盖激活、取消激活、进入后台、回到前台及断开。比较可见控制器、活动场景、引擎与[计划消息](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterViewController.mm#L1053)。仅失去活动状态无法确定已进入后台。 |
| [`FocusManager`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1673) · [`WidgetsApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1461) | 该版本原生 Android 和 iOS 关闭焦点管理器自身的生命周期响应。桌面宿主可能不同。应用观察者会保留生命周期状态。另行核对焦点节点和键盘。 |

## 绑定与观察者矩阵

| D | R | I | H | P |
| --- | --- | --- | --- | --- |
| [`detached`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2389) | [`resumed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2409) | [`inactive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2440) | [`hidden`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2453) | [`paused`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2463) |

[绑定](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binding.dart#L313) 接收目标。没有先前绑定状态时（`∅`）只生成目标，状态相同时无输出。其余转换按枚举正序或逆序进行，新目标为 `D` 时走到 `P` 再回到开头。因此即使[调试边检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binding.dart#L372) 接受直接转换，`D` 到 `P` 仍生成 `R → I → H → P`。仅凭检查不能推断生成顺序。

若[监听器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L67) 已绑定、先前状态相同且提供了全部钩子，[每次变化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L214) 依次调用表中钩子及 `onStateChange`。之后接入只读当前状态，不重放历史。源码对照的 30 对中有 5 条空路径，长度 1 有 13 条，长度 2 有 6 条，长度 3 有 4 条，长度 4 有 2 条，共发出 45 个状态。此为按转换方向进行的静态交叉核查。

| 先前 | 目标 | 发出顺序 | 钩子 |
| --- | --- | --- | --- |
| ∅ | D | D | `onDetach` |
| ∅ | R | R | `onResume` |
| ∅ | I | I | `onInactive` |
| ∅ | H | H | `onHide` |
| ∅ | P | P | `onPause` |
| D | D | — | — |
| D | R | R | `onResume` |
| D | I | R → I | `onResume` → `onInactive` |
| D | H | R → I → H | `onResume` → `onInactive` → `onHide` |
| D | P | R → I → H → P | `onResume` → `onInactive` → `onHide` → `onPause` |
| R | D | I → H → P → D | `onInactive` → `onHide` → `onPause` → `onDetach` |
| R | R | — | — |
| R | I | I | `onInactive` |
| R | H | I → H | `onInactive` → `onHide` |
| R | P | I → H → P | `onInactive` → `onHide` → `onPause` |
| I | D | H → P → D | `onHide` → `onPause` → `onDetach` |
| I | R | R | `onResume` |
| I | I | — | — |
| I | H | H | `onHide` |
| I | P | H → P | `onHide` → `onPause` |
| H | D | P → D | `onPause` → `onDetach` |
| H | R | I → R | `onShow` → `onResume` |
| H | I | I | `onShow` |
| H | H | — | — |
| H | P | P | `onPause` |
| P | D | D | `onDetach` |
| P | R | H → I → R | `onRestart` → `onShow` → `onResume` |
| P | I | H → I | `onRestart` → `onShow` |
| P | H | H | `onRestart` |
| P | P | — | — |

此处理器在 `R` 和 `I` 开启[帧调度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L416)，在 `D`、`H` 及 `P` 关闭。这只是一个条件，不能证明两次同步变化间已产生帧。[观察者](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1344) 独立接收通知。[退出请求](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L205) 单独处理，也可能[缺少事件](https://api.flutter.dev/flutter/dart-ui/AppLifecycleState.html)。

## 重载与重启

| 操作 | 边界 |
| --- | --- |
| [`onRestart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L252) | 从 `P` 到 `H`。不能证明出现新隔离区、原生二进制重建或数据恢复。 |
| [热重载](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L955) · [`performReassemble`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1715) | 调试重载成功时可以保留状态并重建已有元素。已有 `main`、`initState` 与已初始化全局值不一定重跑。身份变化仍可新建状态。检查重载拒绝与[顺序限制](https://api.flutter.dev/flutter/widgets/State/reassemble.html)。 |
| [`Image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L1224) · [`PaginatedDataTable`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/paginated_data_table.dart#L371) | 215 个已解析状态类型中仅 2 个采用非基础 `reassemble`。一个重新解析图像，另一个更新缓存。使用基础实现时仍可能重组子树、构建、布局或绘制。 |
| [热重启](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L604) · [完整重启](https://docs.flutter.dev/tools/hot-reload) | 调试热重启重新开始 Dart 执行并丢失先前内存应用状态。完整停止并启动可反映原生代码变化。分别记录二进制、隔离区、进程、恢复数据及持久存储。对照干净启动与恢复启动。 |
