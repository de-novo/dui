# dui 架构

[English](../en/architecture.md) | 简体中文 | [한국어](../ko/architecture.md)

> 译文更新中。详细规则与检查命令以[英文原文](../en/architecture.md)为准。

<a id="rust-policy"></a>

**DUI 内部凡是能用 Rust 实现的部分，一律使用 Rust。** 这包括产品代码、运行时行为、适配器、开发工具、生成器、验证、测试和测试夹具。可行时将 Rust 编译为 WebAssembly。优先使用自动生成的绑定。如果宿主或官方工具链要求其他语言，仅用该语言实现入口与数据传递，在 PR 中说明原因。现有非 Rust 代码仍是迁移目标。任何平台所需的代码即使变长也全部迁移，未使用的代码直接删除而不迁移（2026-12-30 决定）。移除旧路径前验证结果等价，并对照真实平台检查已知差异。开发者的应用仍执行自己的构建产物。

运行 `cargo run --locked -p dui-check -- rust-policy origin/main` 比较当前提交和基准分支。PR 检查会拒绝新增的 `.mjs` 路径，包括重命名产生的路径。删除 `.mjs` 文件时，必须将逻辑直接迁移到 Rust，禁止新增可执行的 `.mts` 文件。允许类型声明（`.d.mts`）。将逻辑转移到现有 TypeScript 文件不算完成迁移。审查者仍须确认宿主绑定是否必要，以及是否有应由 Rust 实现的逻辑。

执行 `npm ci --prefix fixtures/toggle` 后运行 `npm run check:capture`，验证 Vite 生产构建、插桩构建和路由发现。Rust 工具先用仓库的 TypeScript 编译器编译适配器，再加载生成的模块。运行 `cargo test --locked -p dui-check --example vite-probes` 在 Node VM 中检查真实浏览器运行时的待处理计时器。

<a id="web-dependencies"></a>

**Web 行为默认由 dui 用 Rust 实现（2026-12-28 决定）。** 保留现有依赖。常规 Web API 工作无需逐项调研外部替代方案。dui 负责 Web API 绑定与行为、DOM 和事件生命周期、状态转换、CSS 解释与模型转换、布局与渲染模型、构建与热重载集成、确定性和执行控制。

只在独立组件的实现和维护成本极高、且输入输出已标准化时考虑新增依赖。例如 GPU 与着色器处理、字体塑形、编解码器、国际化和 JavaScript 引擎。GPU 后端可以执行绘制操作，dui 仍负责 WebGL 和 WebGPU 的绑定、状态、校验、错误和读回行为。

只有在上游维护可靠，且集成、升级和兼容性维护的长期成本低于自行实现和维护时，才引入新依赖。在 PR 中附上注明日期的证据链接，例如受支持的版本或维护分支、对重大缺陷和安全问题的响应，以及工具链和平台兼容性记录。流行程度或单次近期提交不足以证明维护质量。没有统一的时间门槛。上游维护不佳、证据不足或自行维护更容易时，用 Rust 自行实现。

提议新增依赖时，说明边界与成本，测量性能，核查[净室合规与来源](../../CONTRIBUTING.md#2-clean-room-rule)和[直接及传递依赖的许可证](../en/architecture.md#62-automated-checks-ci-fails-on-any-violation)。保留固定输入、隔离、网络阻断、资源限制、默认无浏览器执行以及无需外部 Node 的单一二进制目标。使用交付的 CLI 和独立浏览器验证行为。仍须满足 [Web 全面验收标准](roadmap.md#web-qualification)。库或演示都不能证明支持。这些示例不代表批准引入任何库或授予许可例外。

<a id="layout-text-data"></a>

**布局文本数据。** [Rust 生成器](../../tools/check/examples/text-data/main.rs)根据[固定的摘要](../../tools/check/examples/text-data/pins.rs)检查每个输入。`dui-layout` 读取 `rules/text` 中打包的词典和断词模式。只有生成器可以下载这些输入。要验证本地副本，请将原始的 `<script>dict.txt` 和 `hyph-<name>.tex` 文件放入 `DIR`，然后运行以下两条命令。省略 `--from DIR` 会通过 HTTPS 下载固定版本的文件。省略 `--check` 会在验证后重新生成所选的数据及其许可证声明。

```sh
cargo run --locked -p dui-check --example text-data -- words --from DIR --check
cargo run --locked -p dui-check --example text-data -- hyphenation --from DIR --check
```

[模块边界与版本](modules.md)

<a id="engine-boundaries"></a>

**可复用的引擎边界**（[实现顺序](roadmap.md#web-implementation-order)，[#2180](https://github.com/de-novo/dui/issues/2180)）。目前 `dui-core` 负责纯逻辑和带版本的数据，`dui-ports` 定义集成接口，`dui-css` 解析样式，`dui-layout` 计算几何信息。Web 工作线程仍使用 Node、jsdom 和编译为 Wasm 的 Rust 规则。以下契约指导迁移。实际画面需要时再提取可独立测试的 Rust 模块。只有独立使用方或依赖边界需要时才创建 crate。

| 职责 | 契约 |
|---|---|
| JS 执行 | 在预算内运行给定的构建产物。按修订记录完成、失败或取消。 |
| DOM 和事件 | 在运行时保留活动节点、回调标识、焦点和事件队列。以值的形式提供观测结果及其来源。 |
| 资源和状态 | 通过可替换的运行时绑定提供时间、随机种子、输入操作、已记录的响应和限定范围的存储。默认保持确定性、阻止网络访问并限制资源。 |
| CSS | 依据已观测事实解析编译后的声明。保留缺失值及来源。 |
| 布局和文本 | 从模型输入和明确的度量值生成共享的框几何信息、换行和文字位置。 |
| 绘制 | 按给定位置绘制带版本的模型。单独报告无法绘制的内容。 |

现有的 `Host` 端口表示开发者的构建或服务器。运行时绑定留在适配器内。保留 `TypeOracle`、`Host` 和 `Renderer`、第 6 节的单向依赖以及单一 `dui` 二进制文件。候选提取、探索策略、卡片和报告留在运行引擎之外。未来的浏览器或编辑器可以复用同一套契约。这项决定不增加运行模式。

从受控输入及其来源（[#1753](https://github.com/de-novo/dui/issues/1753)）开始。把执行观测转换为可回放的状态转移（[#2043](https://github.com/de-novo/dui/issues/2043)）。发布修订结果前拒绝已过期的结果（[#1931](https://github.com/de-novo/dui/issues/1931)）。比较同一修订和输入的增量更新与完整重算，包括状态标识、证据、几何信息和绘制结果。对每个边界单独测试，并在交付路径中验证。记录输入规模、耗时、峰值内存和每次更新重复的工作量。明确标出未测量的阶段。

[状态提取与回放](state-machine.md)定义通用模型、探索规则和验收案例。

[运行约定](roadmap.md)区分当前行为和迁移目标。`dui-core` 不执行 I/O，相同输入产生相同结果。`dui-ports` 定义边界，CLI 连接适配器。`dui-layout` 计算几何与文字位置，GPUI 绘制模型。

[决策](../en/architecture.md#4-finalized-decisions-2026-11-20) · [依赖与检查](../en/architecture.md#6-dependency-direction-and-enforcement) · [工作流程](workflow.md)

<a id="62-automated-checks-ci-fails-on-any-violation"></a>
### 6.2 自动检查中的 lint 与核心纯度

完整的检查列表见[英文原文](../en/architecture.md#62-automated-checks-ci-fails-on-any-violation)。

- **Lint**（`Source style` 的 `style-lints` 作业）：Clippy 检查工作区的所有 crate，包括测试和示例，任何警告都会失败。所有产品代码禁止 `unwrap_used`，`dui-core` 禁止 `iter_over_hash_type`。`wildcard_enum_match_arm` 只在根文件写明的 crate 中禁止。目前尚未强制的有：[#2996](https://github.com/de-novo/dui/issues/2996) 所列 crate 中的这一 lint，以及 `apps/desktop`、`adapters/render-gpui` 等独立 Cargo 工作区的所有 lint。Rust 版本固定，只通过 PR 升级。本地运行 `cargo clippy --locked --workspace -- -D warnings -D clippy::unwrap_used` 和 `cargo clippy --locked --workspace --all-targets -- -D warnings`。
- **核心纯度**（`npm run check:deps`）：`dui-core` 的源码（包括单元测试）不得使用 `std::fs`、`std::io`、`std::net`、`std::process`、`std::env`、`SystemTime`、`Instant::now`、`thread_rng` 或 `rand::`。该检查只读取文本，无法发现经由其他 crate 的调用。

<a id="63-project-owned-design-audit"></a>
### 6.3 项目提供的设计检查

Rust 示例 `cli-cases` 在各自的临时项目中检查真实 CLI 输出。运行 `npm run check:design-audit` 对照项目规范检查捕获的节点并验证检查器失败的情况。`npm run check:box-model`、`npm run check:settle`、`npm run check:query-params` 和 `npm run check:audit` 共用此工具。运行最后两条命令前，用 `npm ci --prefix fixtures/toggle` 安装示例。审计还需要在 `DUI_GPUI_WEB_DIR` 指定已构建的查看器，并在 `DUI_CHROMIUM` 指定 Chrome。

npm 脚本 `check:android`、`check:ios`、`check:tui`、`check:p2-rules`、`check:tsx-model`、`check:large-router` 和 `check:html-model` 运行 `cli-cases` 的其他检查，不需要浏览器。`check:electron`、`check:universal-web`、`check:branch-diff`、`check:reliability`、`check:vite7`、`check:map-mocks`、`check:real-api`、`check:ui-sdk-primitives`、`check:radix-nextjs`、`check:auth-pr-diff`、`check:m1`、`check:i18n`、`check:transitions`、`check:fact-overlays` 还需要 Chrome。`check:comments`、`check:diff`、`check:example`、`check:viewer`、`check:viewer-renders` 和 `check:map-thumbnails` 需要 Chrome，以及在 `DUI_GPUI_WEB_DIR` 指定的已构建查看器。`check:browserless-map`、`check:hot-reload` 和 `check:source-inputs` 不需要浏览器，只需在 `DUI_GPUI_WEB_DIR` 指定已构建的查看器。`check:jsx-locals`、`check:field-shape`、`check:state-attributes`、`check:factory-defaults`、`check:svg-card-geometry`、`check:shadow-host-boundaries` 和 `check:astro-hot-reload` 在 Chrome 中打开该查看器。`check:desktop-search` 需要 Chrome，并会构建 `apps/desktop`。`check:swift-map` 需要装有 Xcode 的 macOS。另有十一项检查没有 npm 脚本：`cargo run --locked -p dui-check --example cli-cases -- web-frameworks ASTRO_DIR` 构建四个框架应用并用 Chrome 捕获；`-- compose` 在 `ANDROID_SERIAL` 指定的一次性 Android 模拟器上点击开关；`-- map-url` 用 Chrome 绘制运行中服务器的页面；`-- project-hot-reload --binary DUI --project DIR --entry FILE --edit-file FILE --token TEXT` 测量任意项目的源码修改生效所需的时间。`-- responsive-preview` 在 `npm ci --prefix fixtures/replay` 之后更改 Chrome 中运行的渲染器的断点；`-- native-map-viewer ARCHIVE` 在查看器中打开原生源码地图的归档。`-- viewer-links` 用按键、点击和轻触跟随大型路由器的链接。`-- viewer-at-rest` 检查无人操作的地图能否画完所有卡片并停止绘制。`-- quickstart INSTALLED DEVELOPMENT` 用两个 `dui` 程序执行 README 中的步骤。`-- source-preview-map` 需要 Swift 6 和 Kotlin 2，并在查看器中打开组件预览。`-- native-map T3CODE ORCA COMPASS` 根据源码绘制三个固定版本应用的地图。

macOS 工作流对固定版本的 iOS 示例运行 `cargo run --quiet --locked -p dui-check -- swift-map-summary MAP GRAPH_COPY`。将 `HA_IOS_COMMIT` 设为固定的提交版本，将 `GITHUB_STEP_SUMMARY` 指向私有文件。该命令记录诊断信息并复制图，然后判定发现结果。迁移分支仅在运行器上保留这两个文件，并跳过两项制品上传。Xcode 提供索引。屏幕验证需要单独的模拟器证据。

`npm run check:component-preview` 需要 Swift 6、Kotlin 2 和 JDK，不需要浏览器。它为预览夹具生成地图，并在保存的状态中按下开关。在 `npm run capture:component` 后加上 `-- DIR`，即可在 `ANDROID_SERIAL` 指定的一次性 Android 模拟器上捕获用 Jetpack Compose 构建的 Kotlin 夹具，并将图片及其来源写入新文件夹。

只有通过 `dui audit RUN_DIR --design MANIFEST` 明确指定可信清单时，CLI 才会运行项目代码。请将以下字段加入采集清单。

```json
{ "designSpec": "./tokens.json", "plugins": ["./token-check.mjs"] }
```

路径必须指向清单目录内的文件。Rust 读取清单和已保存的报告。对于渲染树非空且已经验证的每个单元格，CLI 都以清单目录为工作目录，按清单顺序运行每个插件一次。CLI 仅在插件的实际路径以 `.mjs` 结尾时启动 Node.js。其他可执行文件直接运行，可能需要自己的运行时。插件拥有调用者的本地权限。每次调用从标准输入读取一个 JSON 对象，并向标准输出写入一个 JSON 对象。标准输出与标准错误合计上限为 8 MiB。

- 输入包含 `version`（1）、`index`（从 0 开始的单元格位置）、`path`、`width`、`state`、`locale`、`scenario`、`renderTree`、`keyboard`、`dismissal` 和 `designSpec`。`keyboard` 和 `dismissal` 在缺少证据时为 `null`。`designSpec` 包含配置的 `path` 和 `content`。`.json` 文件按 JSON 解析，`DESIGN.md` 等文件按 UTF-8 文本读取。
- 输出必须包含 `findings`，还可以包含未验证原因列表 `unverified`。每项发现均包含 `rule`、`severity`（`info`、`warning` 或 `error`）、`nodeId`、`rect`、`summary`、`measured`、`expected` 和可选的 `specRef`。节点 ID 和矩形必须与采集时的同一节点匹配。
- 覆盖率报告的 `designAudit` 包含单元格位置和插件路径。通过时退出码为 0，发现问题或缺少证据时为 5，配置无效时为 2，插件运行失败、响应格式错误或超过 30 秒时为 3。

[示例检查器](../../examples/design-audit/token-check.mjs) 从[项目规范](../../examples/design-audit/tokens.json)读取标签、计算样式属性和令牌。它接受计算样式字符串和 6 位 sRGB 十六进制颜色。

```sh
dui run examples/design-audit examples/design-audit/dui.json ./capture
dui audit ./capture --design examples/design-audit/dui.json
```

使用 `cargo test --locked -p dui --test design_audit_cli` 运行[可执行插件测试](../../crates/dui/tests/design_audit_cli.rs)。测试会构建 Rust 检查器，在启动 CLI 时清空 `PATH` 并检查插件调用、报告及退出码。
