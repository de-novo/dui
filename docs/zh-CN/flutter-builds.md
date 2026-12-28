[English](../en/flutter-builds.md) | 简体中文 | [한국어](../ko/flutter-builds.md)

# Flutter 移动构建证据

本次分析 [dui 0fe27945f](https://github.com/de-novo/dui/tree/0fe27945f940c353290b38ff82fcdfd32a3bd306)、[Flutter 3.50.4](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/docs/en/flutter-audit.md) 和 Dart 3.14.4 源码。框架 `fd84ba6db81a704a5cc59ea539c3ecc244c930b3` 指定的[引擎](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/bin/internal/engine.version)为 `9cd60c2018612c4602571f959abc20236181c996`。下列引擎链接指向框架检出版本。另行核实实际二进制和缓存，尤其注意本地引擎。未构建、安装依赖、导出归档或启动应用。

项目源码范围、中间内核、打包二进制、活动元素与图像的标识不同。通过构建记录及所选帧关联。仅凭包无法确认运行时组件树、构造参数、所选分支、样式生效值或布局。见[宿主观测](flutter-host.md)与[场景](flutter-host-scenarios.md)。

## 固定输入

| 阶段 | 记录 | 变化原因 |
| --- | --- | --- |
| 项目 | 版本及本地差异哈希、包根、入口、`pubspec.yaml`、锁、覆盖、SDK 约束与解析后配置 | 解析实际库和构造器，含[独立 UI 包](flutter-packages.md)及本地路径。 |
| 配置 | 目标系统、架构、最低系统、构建模式、变体或方案、SDK 和工具版本、已脱敏定义标识、编译选项、[变体解析](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/common.dart#L313) | 条件导入、环境常量、路由、平台分支及所选[资源](https://docs.flutter.dev/deployment/flavors)可能不同。 |
| 生成输入 | 应用生成 Dart 输出摘要、[本地化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/localizations.dart#L16)、[插件注册](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/dart_plugin_registrant.dart)、[原生构建与链接钩子](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/native_assets.dart#L34) | 缺生成符号、委托、链接库或注册顺序变化可能阻止进入或改变分支。钩子会执行代码。 |
| 编译 | [内核快照](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/common.dart#L172)、目标、包配置、源码依赖、优化、[组件创建跟踪](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/common.dart#L287)、混淆与符号 | 公共内核目标写入 `app.dill`，发布时排除创建跟踪。可达性、裁剪和符号标识取决于具体构建。 |
| 打包 | 构建 ID、归档摘要、实际文件列表、设备分包或框架切片、引擎与应用哈希、包标识及延迟模块 | 暂存目录、发行包与安装集合可能不同。缺失证据保持缺失，不公开秘密或签名材料。 |

## 模式与执行

按标准移动[构建模式](https://docs.flutter.dev/testing/build-modes)。[固定版本模拟器检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_info.dart#L601)只接受调试模式。代表性移动性能需真机。DUI 默认路径不启动模拟器。下列产物来自官方资料推断，未确认具体应用或设备结果。

| 模式 | 执行 | 证据边界 |
| --- | --- | --- |
| 调试 | 移动 JIT、开发服务、断言与[热重载](https://docs.flutter.dev/tools/hot-reload) | 保留调试专用分支与插桩。区分重载、重启和冷启动。 |
| 性能分析 | 移动 AOT 及部分跟踪和分析能力 | 在实际目标测量。组件测试进程无法提供此性能数据。 |
| 发布 | 优化移动 AOT，无常规调试断言与开发服务 | 对应原版运行前，发布行为未确认。不可按优化符号或资源清单统计组件。 |

## 构建产物

| 目标 | 官方路径 | 读取与核查 |
| --- | --- | --- |
| Android 调试 | [资源任务](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/android.dart#L51) · [加载器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/loader/FlutterApplicationInfo.java#L9) | 核实 `flutter_assets` 下从 `app.dill` 复制的 `kernel_blob.bin`、`vm_snapshot_data`、`isolate_snapshot_data` 和资源。分别检查实际 APK 项、Android 清单与引擎加载。 |
| Android 性能分析与发布 | [AOT 任务](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/android.dart#L173) · [Gradle 暂存](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/gradle/src/main/kotlin/tasks/CopyFlutterJniLibsTask.kt#L58) | 每个 ABI 的 `app.so` 变为 `libapp.so`。区分 `libflutter.so`、应用库、原生依赖及延迟加载单元。核实所选 ABI 的基础包和已交付分包。 |
| Android APK 与 AAB | [APK 命名](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/android/gradle.dart#L1276) · [应用包查找](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/android/gradle.dart#L1297) | 根据实际变体与模式检查 `build/app/outputs/flutter-apk` 和 `build/app/outputs/bundle`。AAB 需交付设备适用的 APK。应用包无法说明运行了哪些分包。 |
| iOS 调试 | [框架桩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/ios.dart#L207) · [资源复制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/ios.dart#L659) | 检查 `App.framework/App` 和 `App.framework/flutter_assets`。调试可含桩、内核、虚拟机与隔离区数据。框架名称不能单独确认 AOT。 |
| iOS 性能分析与发布 | [AOT 汇编](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/ios.dart#L133) · [Xcode 嵌入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/bin/xcode_backend.dart#L336) · [引擎](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterDartProject.mm#L127) | 分开应用 AOT、引擎 `Flutter.framework`、资源、插件库、符号及架构。核实嵌入和实际所选框架。模拟器切片无法证明设备切片。 |
| iOS 应用、归档与 IPA | [归档路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/ios/application_package.dart#L146) · [导出](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/build_ios.dart#L527) | 区分 `.app`、`build/ios/archive/*.xcarchive` 与 `build/ios/ipa/*.ipa`。归档成功也可能未导出，例如关闭签名时。核实实际产品和包 ID。 |
| 嵌入模块 | [AAR](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/build_aar.dart) · [iOS 框架](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/build_ios_framework.dart) | 逐个嵌入的 Flutter 表面记录原生宿主应用、引擎生命周期、初始路由、消息通信器及视图标识。模块产物缺其所属原生层次。 |

区分 [Android 指南](https://docs.flutter.dev/deployment/android)的示例 `app.aab` 与[工具示例](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/android/gradle.dart#L1337) `app-release.aab`。依据记录的构建结果与实际变体确定。[iOS 指南](https://docs.flutter.dev/deployment/ios)解释导出位置。分别核实归档和导出产品。

## 资源、字体及重载边界

- 原生应用检查[资源组装](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L648)、`AssetManifest.bin`、`FontManifest.json`、声明、包资源键、变体、变换文件及实际字节。用 [AssetManifest](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_manifest.dart#L24)查询逻辑资源与变体。仅缺[旧 JSON 文件](https://docs.flutter.dev/release/breaking-changes/asset-manifest-dot-json)符合预期。在实际上下文再次检查所选包与所得图像键。
- 记录[字体子集化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L29)、字体哈希、字体族与包、回退、轴、字形覆盖和[文字度量](flutter-text.md)。清单字体名无法证明字形使用了哪种字体。核实异步加载、图像解码尺寸、加载失败与[资源解析](https://docs.flutter.dev/ui/assets/assets-and-images)。
- 分开记录[延迟组件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/deferred_components.dart)与[已安装代码资源](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/native_assets.dart#L302)。注册、加载实现和实际回复是不同证据。缺少可选代码时可能进入错误或加载分支。

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| B01 | 相同入口，不同变体或环境常量 | 比较所选代码、路由、本地化和资源。拒绝过时中间产物及复用的源码映射。 <a id="case-b01"></a> |
| B02 | 同版本调试内核、性能分析和发布 | 比较生成代码、断言行为、创建位置、实际链接插件和资源。无关联时不得转用调试专属位置。 <a id="case-b02"></a> |
| B03 | 仅有 1×、2× 和 4× 资源。测试 1.25、2、3、3.01 及 5。 | [选择规则](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L348)分别预计 2×、2×、2×、4× 与 4×。分别核查键与所选倍率、解码尺寸及绘制逻辑尺寸。 <a id="case-b03"></a> |
| B04 | 完整及子集图标字体、缺字体、迟加载及混合文字 | 比较字形可用性、回退、换行和重排。仅字体名一致不足。 <a id="case-b04"></a> |
| B05 | 延迟界面交付前、成功后及失败后 | 比较所选组件、加载器状态、错误与重试。活动树外项目保留为未观测。 <a id="case-b05"></a> |
| B06 | 分别更改构建常量、组件主体与初始状态。对照[重载](https://docs.flutter.dev/tools/hot-reload)、重启与冷启动。 | 热重载成功时保留现有状态，不重新运行 `main` 或已有 `initState`。核实实际接受的更新、保留键与显示版本。原生更改等必要时重新构建。 <a id="case-b06"></a> |
