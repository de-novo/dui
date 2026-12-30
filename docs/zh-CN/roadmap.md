# dui 运行约定与路线图

[English](../en/roadmap.md) · [한국어](../ko/roadmap.md) · [简体中文](../zh-CN/roadmap.md)

从这里开始。目标是复现构建或保存后的界面，说明状态、输入与缺失证据。英文文档记录决策，GitHub 跟踪工作。里程碑定义验收条件，实际支持范围需另行验证。

[模块边界与版本](modules.md)

<a id="visual-priority"></a>

## 优先在所有平台复现界面

**2026-12-28 · [#2238](https://github.com/de-novo/dui/issues/2238) · [#2240](https://github.com/de-novo/dui/issues/2240) · [#2250](https://github.com/de-novo/dui/issues/2250)**. 按下列顺序逐个平台实现。通过 CLI 复现真实界面及其可见变化，独立对比两个查看器并记录回归用例，再进入下一平台。失败的用例保持未解决状态。Web API 全量验证和用 Rust DOM 替换 jsdom 的工作单独进行。

1. **复现界面。** 记录项目修订版本、输入和视口。将两个查看器中的布局、文本、图像、颜色和裁剪与独立取得的平台输出对比。
2. **复现变化。** 重复同一用户操作，对比随后的界面、焦点和可执行的下一步操作。支持实时更新时，验证最后一次保存的内容、状态保留及修复错误后的恢复情况。逐例记录差异和缺失的证据。
3. **按用例确定前置工作。** 优先解决阻碍执行、无障碍访问、界面显示或下一步操作的问题。例如，提供受控的会话值并检查登录后的界面。该用例只能证明观察到的行为。其余存储 API 留作后续工作。

<a id="framework-demos"></a>

### 各平台完成视觉支持后的演示

每个平台完成视觉支持后，为该平台的每个框架演示 2 个不同且广泛使用的开源项目。按框架分别计数。例如，iOS 的 SwiftUI 和 UIKit 各选 2 个，共演示 4 个。Web 候选项目包括 Grafana 和 shadcn-admin。 [#2247](https://github.com/de-novo/dui/issues/2247)

记录上游修订版本、框架、使用条款和署名要求。使用示例数据展示初始界面和用户操作后的可见变化。说明缺口，演示结果不参与支持判定。对外发布须另行批准。

### 长期目标 · 以模块化方式支持非视觉 API

各平台独立的非视觉行为推迟到视觉支持之后。沿用现有端口和单一二进制文件，将存储、权限、后台消息等能力划分为可独立测试的 [Rust 模块](architecture.md#engine-boundaries)。为每个模块定义受控输入、可观测结果、错误和事件顺序。在现有隔离和资源限制下，逐个模块与独立观测的平台行为对比。可见效果通过带版本的模型传递。未解决的用例保留在清单中，不指定交付版本。任何状态都不显示的行为在任何平台上都不是发布条件。

<a id="default-pipeline"></a>
<a id="execute-built-js"></a>
<a id="compile-level"></a>
<a id="never"></a>

## 执行与证据

1. 读取构建产物或开发者启动的本地服务器响应。使用编译后的 CSS。源码分析提供位置、候选状态与有标记的静态预览。类型只取自项目的官方工具。

2. 使用固定时钟、种子、受控资源、取消机制和内存与时间限制执行网页构建。仅当前版本的成功结果可替换预览。保留失败原因。禁止为填充卡片启动浏览器、模拟器或仿真器。显式验证单独运行。

<a id="swappable-renderers"></a>
<a id="gpui-app-boundary"></a>
<a id="swiftui-screen-discovery"></a>

3. 为每项观测保留节点、部件、状态、单位、顺序、环境和来源。Rust 解析语义并写入统一的版本化模型。无法表示的最终值保留在 `unmodeledStyle`。由 `dui-layout` 计算几何与文字位置，GPUI 绘制。发现 SwiftUI 路由仅证明声明存在。

4. 按起始状态、动作、给定响应和结果状态记录转移。区分候选与观测到的边。仅凭像素相同不能合并状态。保存时更新受影响的状态和视口，丢弃迟到的旧结果。

**Flutter 默认保持静态分析。** [官方组件测试宿主](flutter-host.md)无需模拟器即可挂载所选 Dart 入口。标准运行器使用回环套接字。项目整体的时钟与随机控制、进程隔离、实际耗时和内存限制尚未验证。[#1495](https://github.com/de-novo/dui/issues/1495) 所需的 M1 16 GB 测量数据尚缺。

## 实现基线 `33208a58f`

网页工作进程仍使用 Node，客户端依赖 jsdom。目标是用 Rust DOM 替换 jsdom([#2749](https://github.com/de-novo/dui/issues/2749))，应用的 JavaScript 仍由 Node 执行。原生 Rust 转换器用于验证工具，CLI 依赖图中尚无此项。已有矩阵统计登记用例，实际应用支持需单独验证。更新基线时重新核实。

<a id="release-gate"></a>

## 完整支持一个平台后才可发布

**暂停发布。目前尚无平台通过完整验证。** 首个目标为 Web。里程碑用于规划工作，不能触发分发。每次 nightly、候选版或稳定版发布前，须对候选提交执行 [#2046](https://github.com/de-novo/dui/issues/2046)。

<a id="ui-scope"></a>

**在所有平台上，dui 支持决定各状态 UI 的内容**（2026-12-30，[#2940](https://github.com/de-novo/dui/issues/2940)）。dui 展示应用每个状态的 UI，运行或读取应用只是为了得到该 UI。此规则适用于 Web、Flutter、React Native、iOS、Android 以及之后的桌面应用。

| 分类 | 含义 | 要求 |
|---|---|---|
| 显示 | 决定状态显示的内容、焦点、无障碍或下一步操作 | 完整行为，按下文验证 |
| 启动 | 应用启动并达到稳定状态所需 | 足以到达该状态，返回真实结果或如实返回“不可用” |
| 均不属于 | 对任何状态的界面都没有影响 | 不实现。列为不支持，并附分类依据 |

不得因难以支持而将 API 归入“均不属于”。出现反例时改回原分类。应用调用不支持的 API 时，在诊断中写明其名称。不得编造结果。

1. 评估前固定官方平台版本、公开 API 与功能清单及各项分类、适用环境与交互路径。具体要求由[分类](#ui-scope)决定。为排除项保留依据。禁止为达标排除不支持的功能。
2. 所有适用输入、状态、单位、默认值、组合与取值类别均须有规则、可运行示例和回归证据。穷举有限集合。对开放值域验证规则、边界与无效输入。分母未知、不支持、占位或缺失观测均阻止通过。
3. 在真实项目中将待发布 CLI 的全新构建、热更新、布局、绘制、状态重放和无障碍结果与独立平台观测比较。测试前确定容差。未解决失败必须为零，并重新验证已通过的平台。
4. 在审核后的矩阵、示例和三语文档中注明证据版本。批准前验证安装。仅在单独评审的变更具备证据缺失即失败的自动检查并取得维护者明确批准后恢复发布。可继续执行不发布的打包验证。

<a id="web-qualification"></a>

### 长期发布条件中的 Web 完整支持评估

**只有[决定各状态 UI](#ui-scope) 的全部内容都能在实际产品中正确运行，才能声明支持 Web。**演示仅用于展示。演示项目的选择、运行结果和截图均不参与支持判定。部分实现仍处于开发阶段。Web 不设部分支持等级。

评估前固定 [Web 清单](platform-inventory.md#web-api)与对比环境（[#2047](https://github.com/de-novo/dui/issues/2047)）。核对标准、浏览器扩展及 Chromium、WebKit 和 Gecko 的差异（[#681](https://github.com/de-novo/dui/issues/681)）。为每一项分类，包括 Worker 与 Worklet 环境、存储、网络、权限和设备。所需 API 在沙箱或参考引擎中无法使用时仍须跟踪，直到有独立证据证明其行为。保持隔离，使用受控输入处理外部影响。

针对“显示”类的每个签名和 API 暴露环境，按适用性验证读写、调用、返回值、异常、事件顺序、异步任务、持久性与跨 API 影响。覆盖权限授予与拒绝、成功、失败、取消和恢复。运行适用的 [Web Platform Tests](https://web-platform-tests.org/)，并用独立用例补齐缺口。通过产品执行路径检查同一份构建脚本。跟踪视觉效果在模型、布局、两个 GPUI 查看器和无障碍方面的表现。对“启动”类，须证明应用到达与参考浏览器相同的状态。仅检查名称是否存在、占位实现、静态回退或模拟响应均无法证明行为。

发布判定（[#2046](https://github.com/de-novo/dui/issues/2046)）要求独立审核所有适用用例，并对同一候选版本执行离线安装验证（[#176](https://github.com/de-novo/dui/issues/176)）。缺失、过期、跳过、结论不明或失败的证据均阻止通过。规范、引擎、环境或依赖版本变化后，相关结果在重新测试前失效。

<a id="v030"></a>

## 各平台里程碑

按 Web → Flutter → React Native → iOS → Android 的顺序推进。分别验证 SwiftUI 和 UIKit、Android Views 和 Compose。每个平台都对比初始界面、用户操作后的界面以及主题或字号变化。共享行为变化时重新检查之前的平台。

| 版本 | 目标 |
|---|---|
| v0.0.1 | Web [#1745](https://github.com/de-novo/dui/issues/1745) |
| v0.0.2 | Flutter [#2038](https://github.com/de-novo/dui/issues/2038) |
| v0.0.3 | React Native [#2241](https://github.com/de-novo/dui/issues/2241) |
| v0.0.4 | iOS [#2242](https://github.com/de-novo/dui/issues/2242) |
| v0.0.5 | Android [#2243](https://github.com/de-novo/dui/issues/2243) |
| v0.1.0 | 五个平台联合稳定性验证 |
| v0.2.0 | 扩展至桌面应用 |

检查官方宿主限制 [#1495](https://github.com/de-novo/dui/issues/1495)

### v0.0.1 · Web

复现真实构建产物或本地服务器的界面，再验证最后一次保存的内容和错误恢复。遵循[实现顺序](#web-implementation-order)。

按 [Rust 状态机里程碑](state-machine.md#visual-milestones) 验证操作重放、所选路径恢复和保存后的最终画面。

<a id="web-implementation-order"></a>

### 优先实现的功能

先打通从开发者的构建产物或正在运行的本地服务器到保存后可重现的画面和下一步操作的流程（[#2180](https://github.com/de-novo/dui/issues/2180)）。优先补齐流程中最先缺失的环节。API 数量和对比次数只衡量清单工作。 在 CLI 下按[引擎边界](architecture.md#engine-boundaries)分离职责，以便独立测试各步骤。

1. 排除加载当前构建产物和在执行限制内运行客户端的障碍。
2. 根据编译后的 CSS、资源、带版本的模型、共享布局和两个 GPUI 查看器重现画面。
3. 重现状态及其转换，包括键盘输入、焦点、点击和接下来可用的操作。
4. 真实案例需要时再接入特殊内容和设备行为。

任何前置条件一旦影响执行、画面、无障碍或下一步操作，就提前处理。这包括请求、会话和存储读取、工作线程以及间接影响，例如 Service Worker 的响应或拒绝权限后禁用的按钮。没有观测证据时保持未验证。这些步骤不改变[议题优先级](workflow.md)。只有维护者可以设置 `P0`。

dui 负责把这些观测与状态标识、绘制和保存后的更新联系起来。WebGL/WebGPU、WebRTC、Web Audio、Bluetooth/USB/NFC、WebXR、Service Worker 和媒体编解码器都保留在完整验证清单中。无需仅为填满清单而开发底层引擎、传输或设备协议栈。有实际需求时按 [Web 依赖规则](architecture.md#web-dependencies)（[#2172](https://github.com/de-novo/dui/issues/2172)）评估独立组件。即使用了依赖，dui 仍负责重现观测到的效果。

### 首个回放案例

使用 [#1753](https://github.com/de-novo/dui/issues/1753) 的受控输入，在 [#2043](https://github.com/de-novo/dui/issues/2043) 中跟踪同一构建画面。支持判定仍须通过 [#2046](https://github.com/de-novo/dui/issues/2046) 的完整审查。

- 从未登录状态开始。提供明确标注的示例会话，覆盖加载中、空结果、成功、错误和重试。不得导入真实会话。记录选定的响应及其来源。
- 固定时钟、种子和环境，回放聚焦、输入和点击。记录起始状态、控件、操作和结果。区分操作被禁用、执行后没有变化和从未尝试。即使两幅画面相同，下一步操作不同时仍须保留不同状态。分别标明候选状态、已观测结果和未访问分支。
- 用交付的 CLI 重复运行该案例。在 390×844 和 1440×920 下，跟踪同一输入从编译后的样式和资源到模型、框和文字位置，再到桌面与 WebAssembly 输出（[#2039](https://github.com/de-novo/dui/issues/2039)）的过程。与独立观测对比，分别记录缺失的环节。
- 验证运行中的服务器（[#1745](https://github.com/de-novo/dui/issues/1745)）和连续保存（[#1931](https://github.com/de-novo/dui/issues/1931)）。一旦获知最新修订，就拒绝较旧任务的完成结果。检查最终绘制的画面，报告从保存到绘制的中位数、p95 和漏更新次数。 打开或更新页面时，如果 CPU 运算持续较久，检查已加载的模块是否有新版本。文件未变时，加载缓慢的页面仍使用原有的执行限额。

将工作线程行为迁移到 Rust（[#2037](https://github.com/de-novo/dui/issues/2037)）前固定每个案例的输入。对比客户端和服务器结果、失败和资源限制。确认行为一致前保留原实现。已迁移路径必须能在没有外部 Node 时运行。用 [#2044](https://github.com/de-novo/dui/issues/2044) 跟踪 CLI 子进程移除，用 [#393](https://github.com/de-novo/dui/issues/393) 跟踪编译后的 CSS 对比。

验证回放前先固定 Rust 矩阵（[#2040](https://github.com/de-novo/dui/issues/2040)）中的案例标识。可运行示例（[#2041](https://github.com/de-novo/dui/issues/2041)）使用这些标识。示例与矩阵行不一致时，CI（[#2042](https://github.com/de-novo/dui/issues/2042)）必须拒绝通过。记录圆角、继承的文本样式、裁剪、禁用的控件和一个不支持的值。用三种语言提供命令和预期结果。整理完整清单的同时即可进行首个案例的工作。

### v0.0.2 · Flutter

从 [Flutter 综合评估](flutter-audit.md)与[待定问题](flutter-next.md)开始。[首次对照](flutter-evidence.md)追踪搜索表单从按钮禁用到提交的过程。[场景索引](flutter-scenario-index.md)将计划案例与观测结果分开。

<a id="v040"></a>

## v0.1.0 · 五个平台联合稳定性验证

在五个平台重复相同的界面、状态转换和主题对比。在扩展到桌面应用之前解决共享功能的回归问题。

## v0.2.0 · 扩展至桌面应用

[#2244](https://github.com/de-novo/dui/issues/2244) 修复五个平台已发现的差异，将同样的检查扩展至桌面应用。分别验证 macOS、GPUI、GTK、Qt 和 WinUI。仅有桌面查看器无法证明支持桌面应用。长期 P2 事项不承诺在此版本交付。Flutter 全量验证和 Web 回归另行评估 ([#2048](https://github.com/de-novo/dui/issues/2048)).

## 每次变更的证据

每项交付对应一个议题和分支。编辑前注明负责的文件、用例 ID、依赖议题和基线提交。在同一 PR 更新相关规则、测试、示例、矩阵和文档。生成器尚未覆盖时链接可运行的测试样例并记录缺口。分别记录声明、观测、转换、绘制、独立比对和回归验证。注明未解决用例和下一步复现方法。

[Architecture](../en/architecture.md) · [SDK](platform-inventory.md) · [Matrix](support-matrix.md) · [Model](source-model.md) · [Workflow](workflow.md)
