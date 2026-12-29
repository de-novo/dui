[English](../en/flutter-host.md) | 简体中文 | [한국어](../ko/flutter-host.md)

# 无移动模拟器的 Flutter 执行

对 [#1495](https://github.com/de-novo/dui/issues/1495)，标准官方组件测试运行器可作为在桌面宿主执行所选 Dart 入口的候选。**Flutter 默认结果保持静态。** [当前 CLI](flutter-migration.md)可发现路由声明。独立构建的 Android 或 iOS 应用、组件测试与交互桌面目标是不同的执行。本次未证明运行器能对整个项目保证时钟、随机、网络、内存或终止条件。

版本与模式按 Flutter 3.50.4 的[构建记录](flutter-builds.md)。使用结果前检查[可观测事实](flutter-observations.md)、[参照宿主清单](flutter-host-evidence.md)及[宿主场景](flutter-host-scenarios.md)。仅静态检查。本次未运行 Flutter 宿主或测量资源。

## 区分运行对象

| 路径 | 无需移动设备 | 证据 | 限制 |
| --- | --- | --- | --- |
| [Dart 分析器](flutter-index.md) | 可以 | 给定配置下的声明、类型与源码范围 | 无挂载元素、布局、插件回复或绘制 |
| 纯 Dart 单元测试 | 纯逻辑可以 | Dart VM 中的所选函数和数据 | 普通 Dart VM 无 Flutter 引擎服务 |
| [组件测试](https://docs.flutter.dev/cookbook/testing/widget/introduction) | 可以 | 官方测试器中的测试内核及所选应用代码、绑定、驱动帧、可查树与几何 | 不同入口、调试模式、测试环境及替代或缺失的原生服务 |
| [桌面应用](https://docs.flutter.dev/platform-integration/desktop) | 有条件 | 独立 Linux、macOS 或 Windows 构建及支持的运行器和插件。可对照共用 Dart 行为。 | 桌面原生窗口及平台分派，可能需要显示器。仅移动端项目可能无法构建。 |
| [集成测试](https://docs.flutter.dev/testing/integration-tests) | 此处仅桌面目标 | [启动所选目标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/integration_test_device.dart#L59)并使用[集成绑定](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/integration_test/lib/integration_test.dart#L156) | 移动集成测试仍需移动目标。真机用于独立验证。 |
| 移动包 | 仅检查 | [编译产物](flutter-builds.md)、标识、资源及切片 | 无证据表明测试器可将 APK、AAB 或 IPA 作为原移动应用运行 |

## 标准组件测试流程

1. [命令](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L449)区分集成与组件测试，并在该路径[强制调试](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L495)。默认启用[测试资源](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L212)。[原生资源钩子](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L563)可先于组件代码执行。执行授权与隔离范围还要包含项目钩子、测试配置与依赖准备。
2. [测试平台](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_platform.dart#L648)选择显式预编译测试内核，或生成监听器并[编译测试入口](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/test_compiler.dart#L310)。记录测试文件、监听器或编译输入、包配置、应用导入、覆盖和摘要。区分构造末端、挂载完整应用根和调用应用启动。单独挂载可能绕过初始化、路由选择或恢复。
3. 常规[设备适配器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_platform.dart#L495)在宿主启动 [flutter_tester](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_tester_device.dart#L81) 进程。[引擎入口](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/testing/tester_main.cc#L582)需要 Dart 内核。记录 ICU、标志、后端、包文件、资源和字体。[实验引擎策略](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/runner.dart#L605)为独立变体。

4. [绑定选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/_binding_io.dart#L19)取决于 `FLUTTER_TEST` 及此前初始化。[IO 平台读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_io.dart#L30)在调试断言路径检查键是否存在并允许覆盖。默认测试器的框架可能报告 Android，`dart:io` 仍看到桌面系统。分开核对继承主题平台、实际系统和引擎。
5. 运行中测试的 [WidgetTester](https://api.flutter.dev/flutter/flutter_test/WidgetTester-class.html) 可查挂载对象。常规测试报告自身不提供完整树或源码模型转换。提取需要另行获准的观测器和独立记录的参照。

## 默认路径准入检查

| 约束 | 固定版本官方行为 | 判定与独立检查 |
| --- | --- | --- |
| 固定时间 | [自动绑定](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L2591)从 UTC 2015-01-01 启动虚拟时钟。[pump](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L2362)推进计划任务。[runAsync](https://api.flutter.dev/flutter/flutter_test/WidgetTester/runAsync.html)可执行真实异步工作。 | 部分确认。比较绑定时间、直接读取的实时时钟和单调时钟、隔离区及插件完成顺序。拒绝不可控依赖。 |
| 随机性 | 未确认全项目种子能覆盖未设种子生成器、原生随机源及其他隔离区。 | 未确认。新进程中以相同种子及事件顺序复现，更换种子仅允许预期变化。测试顺序种子不足。 |
| 无网络 | [默认 HttpClient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/_binding_io.dart#L75)返回 400。标准运行器打开[本地监听](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_tester_device.dart#L86)，以[回环](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_platform.dart#L46)和 [WebSocket](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_platform.dart#L282) 连接。 | 完全禁止套接字时不满足。替代客户端无法证明进程树隔离。准备和执行阶段连同工具通信均须独立核验隔离。约定确定前保持阻塞。 |
| 内存 | 工具、编译器、测试器、隔离区、资源与原生钩子均占用。未证明整棵进程树有上限。 | 未测量。区分整项任务峰值和各进程峰值。核实受控超限后的清理。 |
| 超时和取消 | [默认测试保护时限](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L2348)为 10 分钟。[pumpAndSettle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L692)默认每次 100 ms，另有绑定时钟的 10 分钟超时。 | 未确认。准备、启动、取帧和关闭须用真实耗时上限。核查取消、迟到结果拒绝和无残留子进程。 |

## 绘制与移动端限制

- [运行器选项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_tester_device.dart#L110)使用检查模式及 Impeller 或确定性 Skia 软件绘制，启用测试字体并关闭自动资源字体。记录实际路径。引擎[注册测试字体](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/common/engine.cc#L186)。[选项帮助](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/common/switch_defs.h#L194) 提及 Ahem。另查[测试字体族选择](flutter-fonts.md)。显式加载有依据的应用字体，比较哈希、字形覆盖、整形、回退与度量。[默认自动绑定](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L2342)禁用阴影。记录全部改动。
- 标准运行器缺少移动嵌入层与[原生插件实现](https://docs.flutter.dev/testing/plugins-in-tests)。注入的平台通道结果标为替代响应。[测试文字输入](https://api.flutter.dev/flutter/flutter_test/TestTextInput-class.html)无法证明系统键盘组合、自动更正或原生选择。平台视图、外接纹理、系统对话框、辅助技术、权限、预测返回、真实字体和设备合成均需在对应原版核实。

## 许可及测量记录

固定版本的[框架许可](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/LICENSE)与[引擎许可](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/LICENSE)为BSD 3-Clause 条件，仅覆盖各自所述源码。依[项目政策](../../CONTRIBUTING.md)逐一核查工具二进制、引擎依赖、插件、字体、样本及再分发产物。宿主能加载系统字体不代表可再分发。整个工具包及发行许可均未确认。

本次无指定 M1 16 GB 测量值。记录宿主系统及 CPU、工具哈希、显示后端、并发数、资源哈希及缓存状态。先用单个工作进程比较冷准备、热准备与重复运行。保留所有样本、实际耗时、CPU 时间、进程树峰值占用、超时、取消延迟和残留进程。分开源码发现、工具启动、编译、首个有效帧、交互、导出和关闭。报告分布、样本数、阈值及失败。判定准入前先确定限制。

只有当前版本、状态和环境的独立验证结果才可能替换标明来源的静态结果。将[隔离和对比场景](flutter-host-scenarios.md)作为默认执行决策的阻塞项。工具包图像仅用于显式验证。
