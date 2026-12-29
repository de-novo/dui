[English](../en/mobile-comparison.md) | 简体中文 | [한국어](../ko/mobile-comparison.md)

# 移动 UI · 首个屏幕与操作

[视觉路线图](roadmap.md#visual-priority) · [屏幕验证](#trials) · [模型查询](mobile-model.md) · [待决事项](#decisions) · [独立演示候选](mobile-demos.md)

**网页优先。下一项移动端对照是 Flutter Compass。** 保留无访客的搜索表单 `PS03`。添加一位访客。在 `PS04` 检查同一提交按钮是否出现可用动作。遇首个差异即停，修复该步并从干净启动复核后再扩大范围。[发布仍暂停](roadmap.md#release-gate)。

2026-12-29 基线 `0540e6d5d7933bbe43bdd7ec27831f2c2687265d` · [dui 输入](../evidence/mobile/comparison/dui.tsv) · [项目输入](../evidence/mobile/comparison/projects.tsv)。[11 个对照计划](../evidence/mobile/comparison/cases.tsv)均为 `unverified`。仅核对源码与已有记录，未构建或运行移动应用。以下命令供后续验证。

按[路线图顺序](roadmap.md#visual-priority)实现。各平台先通过实际产品路径验证一个真实屏幕及下一步动作。用下方单独控件案例定位失败原因。纳入覆盖范围前核实项目是否满足当前稳定主版本要求。旧主版本按项目记为 `unsupported`。

## 核对命令选择的路径

1. 记录项目目录与 `appRoot`。无显式运行目标时，[`dui map PROJECT`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/cli/map.rs#L16-L33) 的 [`capture_target`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/screen_map.rs#L24-L41) 先检查初始框架路径，再检查 [`target`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_map.rs#L26-L74)。字符串 `host`、`path` 或 `surface` 会跳过这次原生选择。否则依次选择匹配的 JS 包、`pubspec.yaml`、Swift 和声明的预览。包含 Android 与 iOS 子项目的 Flutter 或 RN 根可能在较早分支被选中。

2. 该分支成功时，即使传入 `--capture` 也会在后续宿主规划前返回。在 `graph.json` 与 `report.json` 检查 `native-source`、[`screenDiscovery`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_map.rs#L222-L280)、限制及空 `cells`。声明总数也含项目配置追加的 [`sourcePreviews`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_map/previews.rs#L110-L164) 节点。将其与唯一路由区分。预览可执行替代基础组件。Flutter 的 [`dart_tool`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_map.rs#L159-L216) 先尝试锁定的离线缓存，随后可能去掉 `--offline` 重试。Swift 映射器可请求索引构建。准备与受限应用执行分别记账。

3. 若进入后续表面选择，跟踪 [`classify_map_surface`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui-core/src/surface.rs#L104-L151) 与 [Android 发现](android-ui.md)。分别检查所选清单、[`AndroidPlan`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/android.rs#L219-L290) 和配置路径。显式 [`/settings`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/fixtures/android-compose/dui.json#L1-L7) 夹具与标签相似的 Kotlin 预览是不同证据。[`ADB`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/android.rs#L640-L677) 采集需要已安装的目标与显式选择。不得为补默认结果启动设备、模拟器或仿真器。

## 构建身份与宿主边界

| 目标 | 对照前核查 | 无模拟器或仿真器时 |
| --- | --- | --- |
| [Flutter](flutter-builds.md) · `v0.0.2` | 固定 [Compass](flutter-compass.md) 的实际入口、提供者、包图、引擎、字体与资源。[`Compass`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/adapters/native-map/flutter/test/discover_test.dart#L239-L276) 测试预期 7 个路由。内置工具固定 analyzer [`14.7.0`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/adapters/native-map/flutter/pubspec.yaml#L5-L10)。独立的 14.8.0 语法调查与未确认的应用锁文件不能证明实际构建。 | [组件测试宿主](flutter-host.md)可挂载选定 Dart 代码、推进帧并检查几何。它使用测试代码与环回套接字。另查移动插件、APK 或 IPA 和原生参考。 |
| [React Native](react-native-builds.md) · `v0.0.3` | 按 OS 固定入口、Metro 响应或内嵌 JS、Hermes 字节码与映射、Codegen 和实际应用二进制。核对包 `0.89.1` 与 iOS 锁 `0.89.0` 差异。实验栈条目 [`0.79.0`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/stacks.toml#L153-L165) 是另一参考。 | [Fantom](react-native-host.md) 可检查部分 React 与 Fabric 测试交互。Yoga 提供给定输入的盒子对照。原生文字、Switch 行为、窗口焦点和原应用送达仍需单独验证。 |
| [SwiftUI](ios-swiftui.md) · `v0.0.4` | macOS 上 [`xcodebuild`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_map/swift.rs#L71-L135) 请求通用 Simulator SDK 索引构建，不启动模拟器。核对方案、应用 UUID、SDK、活动场景及已加载资源。区分 SDK 26.5 快照与 [27.3 参考](ios-host.md)。 | 索引定位声明。在兼容目标上 `ImageRenderer` 可检查部分绘制。另验嵌入视图缺失、焦点和实际窗口输入。 |
| [UIKit](ios-uikit.md) · `v0.0.4` | 匹配包、故事板或程序入口、实际场景、窗口、导航控制器及可见子项。先核查托管边界再归类屏幕。 | [Catalyst](ios-host.md) 可提供兼容 Mac 构建的几何与颜色。分离窗口和模拟器运行时样本不能证明活动 iPhone 会话。 |
| [Views/XML](android-sdk.md) · `v0.0.5` | 匹配构建变体、合并清单、启用的启动入口、已安装 APK 拆分包、资源、主题与加载后的层级。仅 AAB 或 AAR 无法确定最前窗口。 | [Layoutlib](android-host.md) 可绘制所选资源配置。在独立运行中验证挂接后生效的主题、活动变化、输入与系统表面。 |
| [Compose](android-compose-sdk.md) · `v0.0.5` | 匹配实际 Kotlin 插件、解析出的 Compose 库、组合所有者、边距、局部值与已存状态。区分预览、稳定与 alpha 版本。 | [Preview Screenshot Testing](android-host.md) 可对比选定预览。它不能证明已安装应用的生命周期、系统边距、事件接收者或恢复。 |

### 从预期根目录开始

从 `flutter/samples` 尝试 `dui map compass_app/app`。区分[7 个声明和至少 13 个候选对](flutter-compass.md)与实际跳转。从 `react/react-native` 使用 [RNTester 探测](react-native-screen.md#probe)。在 macOS 按对应方案核查 [`dui map ./ha-ios` 与 `dui map ./wiki-ios`](ios-projects.md)。对 [Android](android-projects.md)，在测试副本明确选择配置前后对比 `dui map ./calc`。记录混合根目录下 [`capture_target`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/screen_map.rs#L24-L89) 的提前返回。

<a id="trials"></a>

## 每个屏幕的最短对照

按实际构建的 OS 分别执行序列。下列均为待验证预期。除待测输入外，固定项目、数据、语言区域、窗口、缩放、字体、事件顺序和版本。

| 案例 | 起始 → 操作 → 预期观测 | 反例或恢复 |
| --- | --- | --- |
| [Flutter · `PS01–05`](flutter-evidence.md) | 先 Android，单独验证 iOS。核对实际认证重定向和 `/search`。在 `390 × 844` 选择大洲和日期，对照零位和一位访客。点击提交按钮内部一次。确认仅保存一次并观察目标页。 | 尝试禁用提交并确认未跳转。保存未完成时再按。区分请求路由与实际呈现的卡片。 |
| [React Native · `RN104–107`](react-native-screen-cases.md#series) | [RNTester](react-native-screen.md) 先验证发现。将 `SwitchExample/basic` 两行记为 A、B。先按 A 再按 B，预期 `Off, On → On, On → On, Off`。分别核对 iOS 和 Android 接收者。 | 再次依次按 A、B 返回。单测受控与禁用示例。比较请求、修正、已提交状态与朗读值。 |
| [SwiftUI · `IR01`](ios-projects.md#ir01) | Home Assistant 在 iPhone 进入欢迎 → 服务器 → 手动输入。`abcdef` 换为 `example`，建议数预期 0 → 2。输入 `example.invalid`，选择 `https://`，核对焦点与字段结果。 | 已有前缀时隐藏建议。关闭且不连接。排除跳过该入口的恢复路径。 |
| [UIKit · `IR02`](ios-projects.md#ir02) | Wikipedia 从 SwiftUI 设置列表进入 UIKit 阅读偏好表。点击自动展开表格的开关，分别在即时、延迟持久化后及重开时核对 `b → !b`。 | 分别测试外部点击、快速再次更改及相邻操作。滚出再滚回，核对复用单元和保存值。 |
| [Views · `AV01`](android-views.md) · [Compose · `AC02`](android-compose.md) | 先隔离控件。对照视图的 `checked` 省略与真值。Compose 从 `/settings` 依次点击通知和提醒，核查 `00 → 10 → 11`。 | 测量实际视口。`AC01` 从 `01` 开始且多一行状态文字。在 `AC02` 重复这两次点击恢复 `00`。 |
| [Views/XML · `AR02`](android-projects.md#ar02) | 计算器中确认启用的启动别名。输入 `2+3`，旋转后按两次等号。预期先 `5` 后 `8`。分别跟踪算式与结果。 | 与不旋转、首个等号后再旋转分别对照。重新定位按键并检查保存的操作数。 |
| [Compose · `AR02C`](android-projects.md#ar02c) | 在同一应用打开设置，确认合并后的默认值。依次点击振动标签与开关。预期 `11 → 01 → 11`，每次仅接受一个变化。 | 重开核对持久化。仅在项目满足条件时用 [`AR01`](android-projects.md#ar01) 单独对照表单和列表。 |

**RN 可能在点击前的发现阶段受阻。** 对[保留的 287 个文件](../evidence/react-native/0.89.1/screen/discovery.tsv)重新应用 [`discoverNavigation`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/adapters/native-map/discover-js.mjs#L1367-L1378) 文本过滤，仍为 0 个匹配。与 [`discoverExpo`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/adapters/native-map/discover-js.mjs#L1935-L1955) 路径分开。若 `dui map packages/rn-tester` 无法识别屏幕，保留限制。深层链接仅作参考路径，不编造屏幕 ID。

## 一次变化应保留的依据

1. **声明 → 观测。** 记录源码、包图、构建摘要、路径、活动窗口、实例、状态所有者、操作目标及前后帧。分离提议值、回调与提交变化。保留下一可操作对象。空映射、宿主缺失、超时或未访问分支保持 `unverified`。

2. **转换 → 布局 → 绘制。** 检查序列化后的[模型](mobile-model.md#switch)，包括状态、单位、生效样式与资源、文字段、无障碍角色、名称、值及可用操作。比对共用布局边界、命中区、基线、层叠和裁剪。仅用该模型分别检查桌面 GPUI 和 Wasm GPUI。确认无法绘制时记录 `unrenderable (reason)`。

3. **独立对照 → 回归。** 使用相同输入对比单独观测的原始构建。仅改外观、仅改实际文字缩放、同时改变两者，再恢复。在测试副本保存一个本地化标签，将最新更新与干净回放比较。分别测试旧结果延迟和构建失败。拒绝旧结果覆盖、证据丢失与无标识回退。保留首个差异的回归案例，共用变更还须复核之前的平台。

### 同一路径的两帧

原生 [`Screen`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui-core/src/model/capture/screen.rs#L9-L62) ID 取决于路径和声明，包含已知的源码行。移行可能改变 ID。多个实例可共用同一声明。[`State`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui-core/src/model/capture/screen.rs#L94-L119) ID 来自屏幕、场景、语言区域及输入。仅凭任一 ID 无法区分窗口、事件顺序或帧。

`dui map attach SOURCE_RUN recordings.json` 要求原始本地 [`sourceSnapshot`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_capture.rs#L38-L104) 和仅含源码的原生图。被引用路径须唯一。一次导入中即使 [`observedPath`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_capture.rs#L158-L201) 或图像不同也会拒绝重复的 [`screenId, runtime, width`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_capture.rs#L115-L145)。宽度 390 下为 `PS03` 和 `PS04` 分别保留帧证据，用外部动作轨迹连接。保留真实宽度与运行时。导入单元仍为 `unverified`。

相同屏幕与运行时下，分两次导入 `/search` 时，即使像素不同也可能得到相同状态 ID。导入将 `scenario` 设为运行时，不带语言区域，仅以 `observedPath` 作为输入，`planIndex` 为 0。ID 不含宽度、图像或计划索引。对照前将每帧关联到原始事件。

<a id="decisions"></a>

## 实现前的决策

- **哪个宿主可替换发现结果？** 在[官方宿主](https://github.com/de-novo/dui/issues/1495)证明隔离、时钟、随机性、数据与通信控制、进程树限制、取消和清理前保留带标识的结果。先确定 Flutter 环回策略。试验失败时保留先前证据和原因。

- **用哪些事实区分重复状态？** 围绕一次保存测试同一所有者及两个窗口。分别保留声明、实例、动作顺序与帧。仅在出现真实差异后决定如何通过[版本模型](source-model.md)传递。

- **哪些差异可接受？** 操作接收者、提交值、文字、阅读顺序与可达性须一致。判定前约定设备证据的几何单位、容差、时间点及遮罩。保留原始差异。[Flutter 资格判定](https://github.com/de-novo/dui/issues/2048)与演示选择分开。
