# dui 架构

[English](../en/architecture.md) | 简体中文 | [한국어](../ko/architecture.md)

> 本文是[英文原文](../en/architecture.md)的简体中文翻译。如有出入，以英文为准。

> 2026-12-25：英文版新增 `dui-loopback` crate（只访问本机服务器的 HTTP 客户端）。本译文尚未同步。
>
> **部分过期**：英文版已加入共享布局引擎（`dui-layout`）架构条目、TypeScript 编译器语义叠加决定与生产服务生命周期/预算（`TypeOracle`，2026-12-04/05）、无浏览器执行构建后 JS 的决定（2026-12-04，#762）以及默认静态先显示、后台执行成功后替换的决定（2026-12-05，#795）和构建后服务器输出执行扩展（2026-12-07，#875/#905）以及 `dui-built-css::remote` 远程样式表和字体获取（2026-12-08，#935）；本节翻译尚未更新。请以英文为准。
>
> 2026-12-18：英文版新增决定：模型样式词汇是各平台屏幕可见概念的并集，而非共同子集；模型尚无法表达的胜出声明保留在 `unmodeledStyle` 中作为受跟踪的缺口，不会按原文直接应用（#1491）。本译文尚未同步。
> 2026-12-18：英文版新增决定：渲染器与整个查看器（地图、卡片、侧边栏、检查器）是同一个 GPUI 应用，桌面端原生运行，浏览器中以 WebAssembly 运行；GPUI 只在 `dui-layout` 计算的位置绘制。另新增决定：原生技术栈也以无需模拟器的官方工具链执行为目标（#1493、#1494、#1495）。本译文尚未同步。
> 2026-12-19：英文版新增了 TypeScript 7.1 稳定编译器 API 子路径与 7.0 `unstable/` 子路径都会从已安装包的 `exports` 中解析，并且 capability 检测不会调用 lazy prototype getter 的说明。本译文尚未同步。
> 2026-12-23：英文版新增 `dui-layout-reads` crate：判定执行中的页面所读取的布局值是否由 `dui-layout` 证明；仅依赖 `dui-core`、`dui-css`、`dui-layout`，且没有输入输出。本译文尚未同步。

> 状态：2026-11-20 决定 · 代码结构的权威来源。设计背景：[设计 v0](design-v0.md)。领域实体与存储端口：[领域模型](domain-model.md)。支持的技术栈：[支持的框架](supported-frameworks.md)。

本文确定 dui 的 Rust 代码形态：架构风格、采用与禁止的模式、模块和 crate 边界，以及 M0 和 M1 的验收标准。与[设计 v0](design-v0.md)重叠时，代码结构以本文为准。

## 1. 风格：函数式核心 + 命令式外壳

dui 是一个 Rust 二进制文件。查找、组合和判定状态由**作用于不可变数据的纯函数**完成（函数式核心）。询问官方编译器、启动开发构建、驱动浏览器、读取文件，以及通过 CLI / MCP 与 AI 交互，由**边缘的薄代码**完成（命令式外壳）。

核心（`dui-core`）的规则：

- **零 I/O**：不访问文件系统、网络、进程、环境变量、时钟或随机数。
- **零 async**：API 中没有 `async fn`、运行时或 future。
- **相同输入，相同输出**：每个函数都是确定性的。来自外部世界的输入（源码快照、编译器答复、渲染观测、AI 推断的事实）都以值的形式传入。

副作用被推到边缘：外壳（`dui-app`）通过端口 trait 执行它们，并把结果作为普通值交回核心。

```mermaid
flowchart LR
  AI[AI agent] -->|CLI / MCP| CLI[dui-cli<br/>composition root]
  H[Human] -->|views, comments| Canvas[GPUI viewer<br/>adapters/render-gpui, apps/desktop]
  Canvas -->|cell comments| CLI
  CLI --> App[dui-app<br/>imperative shell]
  App -->|values in, values out| Core[dui-core<br/>pure functional core]
  App -->|calls| Ports[dui-ports<br/>TypeOracle / Host / Renderer]
  Ports -.implemented by.-> Adapters[crates/adapters/*]
  Adapters -->|official compilers, dev servers, browsers| World[(outside world)]
```

在平台边界共享渲染和测量流程。能够在 Chromium 中运行的 Web 应用共享浏览器导航、截图和布局测量。对于浏览器无法观测而源声明能提供的事实，添加路由器或编译器规则。适配器输出通用屏幕图，使卡片、存储与覆盖率在各框架上保持相同语义。

## 2. 采用的模式

### 2.1 函数式核心 + 命令式外壳

| 作用 | Rust 形式 |
|---|---|
| 让所有逻辑无需编译器或浏览器即可测试 | `dui-core` 只有作用于拥有 / 借用数据的纯 `fn`。外壳收集输入、调用核心、执行返回的副作用 |
| 让副作用可见 | 副作用是值（`Effect` 枚举，§2.6），绝不是分析中的隐藏调用 |

### 2.2 端口与适配器

流水线的三个主要 I/O 契约位于 [`dui-ports`](../../crates/dui-ports/src/lib.rs)。

| 契约 | 操作 | 实现 |
|---|---|---|
| `TypeOracle` | `facts` 提供事实。`type_service` 可为编译器查询打开 `TypeOracleSession`。释放会话时其生命周期结束。 | `TypeScriptSemanticOracle` |
| `Host` | `start` 返回适配器为开发构建定义的 `Session`。源码转换由语言适配器负责。 | `ViteHost` 返回 `RunningHost`。 |
| `Renderer` | `execute_browserless` 和 `execute_browserless_with_resize` 执行已构建的代码。`capture` 和 `capture_batch` 是独立操作。 | `BrowserlessRenderer` 负责执行，`AdbRenderer` 负责设备捕获。 |

[二进制程序](../../crates/dui/src/surface.rs)注册 `SurfaceAdapter` 的具体实现。`SurfaceRegistry::prepare_run` 根据清单选择适配器，在捕获前检查环境。`capture: false` 的计划跳过环境检查。适配器仍会收到该计划，且不得启动重型渲染器。CLI 仅在选择或预检失败时写入拒绝报告。`run` 启动后，报告由适配器管理。

持久化具有独立的契约。`AppStore` 在领域模型 §5 的五个仓库基础上增加归档和二进制对象操作，由 `SqliteStore` 实现。`npm run check:deps` 检查工作区的依赖方向。运行测试覆盖适配器选择、环境检查和报告归属。

- **`TypeOracle`** 向项目自己的官方编译器（完全相同的版本）询问符号和类型。每个答复带有查询 ID 和 `Known | Unknown(reason)`。AST 找候选，编译器判定类型；AI 只补空缺，并记录为 `Inferred`。
- **`Store` 端口**（[领域模型 §5](domain-model.md#5-存储端口)）是在 `dui-core::storage` 中基于纯 `dui-core::model` 聚合与值对象、按限界上下文拆分的持久化接口（`WorkspaceRepository`、`RunRepository`、`ArtifactStore`、`CacheRepository`、`CommentRepository`，组合为 `Store`）。具体存储后端（本地文件归档、基于 `rusqlite` / Drizzle 的 SQLite，或未来的远程 API）作为适配器位于这些端口之后；`dui-core` 零存储依赖。
- 端口 trait 可以是 `async`，因为适配器要与进程和浏览器通信。async 止于 `dui-ports`；`dui-core` 永远看不到它。
- 框架知识**绝不**作为核心中的代码：没有 `if framework == …`，没有按技术栈划分的插件层级。它放在规则包（§2.5）或某一个适配器 crate 中。

对应示例：React 和 TanStack Query 是规则包；Vite 是 `Host`；通过 CDP 的 Chromium 是 `Renderer`；TypeScript 是 `TypeOracle` 加注入变换。Rust Web 应用复用同一个 Chromium 渲染器。

### 2.3 不可变数据与按阶段区分类型的流水线

每个阶段有自己的类型，因此后面的阶段不会误收前面阶段的数据：

```rust
queries(&SourceSnapshot) -> Vec<TypeQuery>
facts(&SourceSnapshot, &CompilerAnswers, &[InferredFact]) -> Facts
model(&Facts, &[RulePack]) -> StateModel
plan(&StateModel, &PlanBudget, &BranchFeedback) -> Plan
jobs(&Plan, &[Width]) -> Vec<RenderJob>
verify(&[RenderJob], &OutcomesByCellId) -> Vec<Verification>
coverage(&[Verification]) -> Coverage
```

- ID 和单位用 **newtype**：`CellId`、`SymbolId`、`StateId`、`Width(u32)`。
- **智能构造器**：外部输入在边界处用 `TryFrom` / `Result` 解析一次（解析，而不是校验）。私有字段让无效值无法被构造。
- 状态用**代数数据类型**：`Evidence = Extracted | Inferred`；`CellStatus = Verified | Unverified(reason) | Unrenderable(reason)`；项目级 `Support = Supported | Unsupported(reason)`。对我们自己枚举的每个 `match` 都是穷尽的。
- **工作区 lint**（根 `Cargo.toml` 的 `[workspace.lints.clippy]`）：`unwrap_used = "deny"`，`wildcard_enum_match_arm = "deny"`。通配 lint 保护我们的内部枚举；在端口边界匹配外部 `#[non_exhaustive]` 枚举时，可以局部使用 `#[expect(clippy::wildcard_enum_match_arm, reason = "…")]`。

### 2.4 确定性变换

- ID 是**规范化数据的内容哈希**，绝不是计数器或地址。
- 输出使用 `BTreeMap` / `BTreeSet` 或显式排序。`dui-core` 中禁止 clippy `iter_over_hash_type`。
- 事实、计划、ID 和判定中不含时间戳、随机值或并发完成顺序。运行元数据（时间、工具版本、OS）记录在结果旁边，而不是结果里面。
- 报告是对格子的 `fold`。

### 2.5 声明式 `RulePack` 数据，与执行分离

- 规则包说明一个已解析的符号代表什么：**包 + 原始符号 + 类型条件 → 槽、状态、代表值提示**。别名和重新导出会匹配到同一个原始符号，因为编译器已经解析过它们。
- 格式：**带版本的小型 JSON schema**（`rules/schema/rule-pack.v1.schema.json`）。**没有 ast-grep YAML 语法层**：匹配基于编译器解析出的符号，而不是语法形状。
- 加载规则包时把它解析为有类型的 `RulePack`（解析，而不是校验）。错误的规则包在加载时就以清晰的错误失败。
- 规则包里**没有脚本、循环或 shell 命令**。多个技术栈都需要的新运算，作为带测试的纯 Rust 函数加入 `dui-core::rules`。
- `RenderJob` 也是普通数据：注入什么、拦截什么、断言什么。

### 2.6 Decider 模式 + `Effect` 枚举

分析保持为纯流水线（§2.3）。**运行编排和交互式画布会话**（运行开始 → 格子已捕获 → 判定 → 人工高亮 / 评论 → AI 重绘 → 文件变更失效）使用 Decider 模式：

```rust
pub fn decide(cmd: &Command, state: &SessionState) -> (Vec<Event>, Vec<Effect>);
pub fn evolve(state: SessionState, event: &Event) -> SessionState;
```

- `Command`、`Event`、`Effect`、`SessionState` 是 `dui-core::session` 中的枚举 / 结构体。不需要任何库。
- `Effect` 把副作用描述为值，例如 `QueryTypes`、`StartHost`、`RenderCell`、`StopHost`、`PersistSnapshot`、`PublishCanvas`、`NotifyAgent`。核心从不执行它们。
- `dui-app` 是 **effect 解释器**：它通过端口或存储执行每个 `Effect`，并把结果变成下一个 `Command`。
- 测试采用 given-when-then：给定事件，执行一个命令，期望得到的事件和副作用。会话可以从事件日志重放。

### 2.7 Typestate

顺序错误成为编译错误：

- `Host<Stopped>::start(self, …) -> PortResult<Host<Running>>`；`Host<Running>::stop(self) -> PortResult<Host<Stopped>>`。只有 `Host<Running>` 暴露其 `Target`。
- `Cell<Planned>::capture(self, …) -> Cell<Captured>`；`Cell<Captured>::judge(self, …) -> Judged`，其中 `Judged` 是一个枚举，持有 `Cell<Verified>` 或其他状态。`Cell<Planned>` 也可以直接变为 `Unrenderable`。
- 覆盖率只接受已判定的格子，因此不能从未判定的格子计算。
- typestate 包装放在状态所在之处：格子状态在 `dui-core::model`，host / 会话句柄在 `dui-app`。端口 trait 保持简单。

### 2.8 RAII 守卫 + 显式 `close(self)`

- 开发服务器进程、Chromium 会话 / 标签页、临时注入目录由守卫类型拥有。
- 正常路径是**显式、可失败**的 `close(self) -> PortResult<()>` / `stop(self)`，会报告错误。
- `Drop` 是 panic 和取消时的**兜底**：尽力清理，`Drop` 中不 panic，并记录警告。`Drop` 从来不是唯一的清理路径。
- 外壳在失败路径上也会清理自己启动的 host 和会话。

## 3. 禁止的反模式

| 禁止 | 原因 | 替代 |
|---|---|---|
| 分析中的隐藏 I/O（在核心里调用编译器或读文件） | 无法缓存、快照测试或重放 | 外壳收集输入；`Effect` 值 |
| `dui-core` 中的 `async` 或运行时类型 | 把逻辑绑在运行时上 | async 只在端口 / 适配器 / 外壳 |
| 核心中的 `if framework == …` 或版本分支（`if react_18`） | 随每个技术栈增长；旧主版本本来就不支持 | 规则包；某一个适配器 crate |
| 字符串表示的状态（`"loading"`） | 无法穷尽检查 | 枚举和 newtype |
| 非测试代码中的 `unwrap()`；对自己枚举的 `_ =>` | 隐藏失败和新变体 | `Result` + `?`；穷尽 `match`（lint 禁止两者） |
| 遍历哈希表生成输出 | 快照不稳定 | `BTreeMap`、排序 |
| 规则格式长成一门语言 | 数据中的逻辑无法测试 | 纯 Rust 函数 + 测试 |
| 深层 trait object 插件层级 | 难以追踪和修改 | 普通数据 + 自由函数；trait 只在 3 个端口 |
| 适配器依赖其他适配器 | 技术栈之间的隐藏耦合 | 共享代码放到 `dui-core` 或 `dui-ports` |
| `dui-app` 中出现具体适配器 | 外壳开始感知技术栈 | 只在 `dui-cli` 中装配适配器 |
| CI 中盲目接受快照 | 静默回归 | 审查快照差异 |
| 没有 fixture 的适配器或规则包 | 支持未经测试 | 没有 fixture 不合并 |
| 复制其他项目的代码；非宽松许可证依赖 | 许可证和洁净室规则 | 只参考思路；允许列表（§6.2） |
| 在默认的 `dui map` / `dui open` / 热重载 / 渲染路径上启动 Chromium、无头浏览器、实时浏览器会话或仿真器/模拟器，或用它们作为填补卡片的回退 | 把产品绑在单一引擎上，占用大量内存，而且慢 | 对带版本模型使用近似渲染器；重型渲染器仅用于 `--capture`、`dui run` 或渲染机器 |


<a id="never-default-path"></a>

### 绝不做的事：默认路径上的高内存渲染

`dui map`、`dui open`、热重载和绘制卡片的默认路径**不得**启动 Chromium 或其他高内存渲染器：禁止无头浏览器、实时浏览器会话、仿真器或模拟器。空白或不完整的卡片保持空白，或显示占位。重型渲染器只允许作为显式选择的像素校验（`--capture`、`dui run` 或渲染机器）。它们绝不能作为默认路径上填补卡片的回退。

此规则不可妥协。同一规则见 [AGENTS.md](../../AGENTS.md#never) 和[路线图](roadmap.md#never)。

<a id="swappable-renderers"></a>

### 渲染器可替换

可长期保留的资产是 AST 提取和带版本的模型。渲染器只读取该模型，不包含模型或业务逻辑。v0.3.0 近似渲染器是置于小型渲染器接口之后的最小 TypeScript/DOM 实现，因此可以替换。从 v1.0.0 起，尝试单一的 Rust/GPUI 画布渲染器：在桌面上以原生方式运行，在 Web 画布中以 WASM 运行。React 外壳留在画布之外。见[路线图](roadmap.md#swappable-renderers)。

## 4. 已确定的决定（2026-11-20）

| 主题 | 决定 | 原因 |
|---|---|---|
| 规则包 | 带版本的小型 JSON schema。没有 ast-grep YAML 语法层 | 匹配基于编译器解析出的符号和类型，而不是语法形状 |
| WASM 插件 | 推迟到 M0 / M1 之后。先用进程内 Rust crate + 有类型 JSON 编译器 sidecar。只有当外部贡献者必须发布规则包数据无法表达的代码时才重新考虑 | 当前边界由内置适配器和数据规则包满足；编译器和浏览器本来就是进程 |
| 版本跟踪机器人 | Renovate，**仅作为外部服务**。它在同一个 PR 中更新 依赖目录（npm fixture 的精确版本）和 lockfile。绝不打包进 dui。提高支持基线仍只在 dui 主版本发布时进行 | 它能跟踪 `stacks.toml` 这类自定义文件。Renovate 是 AGPL-3.0，因此其代码绝不随 dui 发布 |
| 黄金渲染用 Chromium | 黄金 CI 固定一个**精确的稳定版构建**。普通运行记录所用的 Chromium 版本 | 区分浏览器变化和应用变化。黄金运行还固定 OS、字体、时钟、随机数和动画；更新 PR 审查差异 |
| salsa | 推迟到性能分析表明与变更无关的重复计算是主要瓶颈时（例如在 MCP 编辑循环中）。先用内容哈希缓存，键为阶段输入加工具和规则包版本 | 核心是纯的，所以以后可以加入增量查询而无需重写 |
| SwiftUI 屏幕发现（2026-11-25 决定，2026-11-27 修订） | 默认路径仅使用语法，并可在任一操作系统上运行。结合官方 macOS 构建的编译器索引仍是可选的精度增强，不是卡片出现的前提。按[路线图规则](roadmap.md#swiftui-screen-discovery)输出声明而非截图 | 屏幕地图应在没有 Xcode 或模拟器的情况下出现。编译器类型稍后可以细化跳转，但结构和大多数目标仅凭语法即可得到 |
| HTML 屏幕快照（2026-11-26 决定，2026-11-27 修订） | Web 截图仍可在 PNG 旁保存不含脚本的 HTML 快照并记录保真度。快照是校验证据，不是默认卡片，也不是 Figma 导出或代码修改的中间格式。默认地图使用带版本的模型和近似渲染器。原生截图只使用 PNG | 实际渲染的副本在比较像素时有用。它仍需要运行应用，因此不属于默认路径 |
| 渲染服务器（2026-11-27 决定，改入校验轨道） | 常驻的官方引擎渲染服务器是可选的像素校验，而不是默认地图。启用时，它是 `--capture`、`dui run` 以及后续其他界面的任务分发器。默认的 `dui map` 和 `dui open` 不启动浏览器 | 默认地图必须保持快速、不绑定平台，并且占用较少内存。并行的官方引擎工作仍有助于可选校验 |
| dui 渲染器（2026-11-27 修订） | v0.3.0 的默认画面是置于小型渲染器接口之后的最小 TypeScript/DOM 近似渲染器，根据带版本模型（含样式属性）绘制。它只读取模型。帧会标注为近似。在保真度限度内与官方引擎帧对齐（包括 GPU 增量渲染器）仍是校验轨道上的研究 | 画布应在不使用浏览器的情况下展示屏幕和关系。渲染器是可替换的部件，而不是长期资产。若重绘声称是官方引擎证据，仍须通过保真度门槛 |
| 默认地图流水线（2026-11-27 决定） | 默认路径是可在任一操作系统上运行的 AST 解析、带版本的 JSON 模型（屏幕、组件、跳转、代码位置、槽位、已声明状态与分支、列表项 schema、字段到 UI 的绑定、样式属性、token 名称），以及 dui 近似渲染器。文件变更后，只重新解析并重绘受影响的模型节点（热重载），无需重新构建应用或启动浏览器。评审者可在 UI 中更改槽位、状态和列表值，而无需运行业务逻辑。第一种语言是 TypeScript/TSX，然后是 Swift syntax only。截图和官方引擎渲染是可选的像素校验，绝不能作为填补卡片的回退 | 目标是屏幕和关系，而不是现场演示逻辑，且不得依赖特定操作系统或渲染引擎。截图之所以慢，是因为它要构建并加载应用；AST 路径预计更快，第 2 阶段会记录测量结果 |
| 样式与设计 token（2026-11-27 决定，Web 输入于 2026-12-05 重新划定） | 模型包含中立样式属性（spacing、color、typography、radius、size、layout），以及为日后 Figma 变量保留 token 名称的 token 层。每个适配器把已证明的样式证据映射到这些属性。在 Web 上，该证据是 compiled/built CSS，以及按 #762 执行应用构建后 client JS 证明的运行时值。任何样式库的源码、palette、class-token 含义、parser 或 special case 都不是受支持输入。运行时 CSS-in-JS 保持为运行时证据或 unresolved | 近似渲染和 Figma 导出需要已证明的样式证据，而不是浏览器回退。未证明的样式保持为占位 |
| 语言适配器（2026-11-27 决定） | 一种新语言只需要一个适配器，把布局元素、已声明状态与数据、导航和样式语法映射到共享模型。模型、近似渲染器、热重载和 Figma 导出均可复用 | 一旦结构进入模型，默认路径上的平台依赖就会消失；添加一种语言不应再需要新的渲染器或浏览器 |
| 可替换渲染器（2026-11-27 决定） | 渲染器只读取带版本的模型。它们不包含模型或业务逻辑。v0.3.0 近似渲染器是置于小型渲染器接口之后的最小 TypeScript/DOM 实现。从 v1.0.0 起，尝试单一的 Rust/GPUI 画布渲染器：在桌面上以原生方式运行，在 Web 画布中以 WASM 运行。React 外壳留在画布之外。基础组件来自 GPUI Kit | 为 Web 单独做 TypeScript 渲染器、为桌面再做一套 GPUI 渲染器会造成重复劳动。提取器和模型应比任一渲染器更长久 |
| 以 Rust 为源码基础（2026-12-25 决定） | dui 自己编写的代码（产品与开发工具）都用 Rust。工具放在不随 `dui` 发布的 crate 中。自有的 JavaScript 只保留在其他程序无法加载别的内容之处，并用 TypeScript 编写：Vite 插件入口、发送到页面的代码片段以及网站。必须由平台官方工具链编译的入口代码保留为 Dart、Kotlin 或 Swift，只负责把值交给 Rust。无浏览器运行时内嵌 V8 引擎，用来运行 Web 应用自己的 JavaScript。其周围的最小 DOM 逐部分迁移到 Rust，每一部分的结果都必须与现在相同。现有 `.mjs` 文件会被移植、替换或删除，不再新增 | 模型、转换器、渲染器以及证明它们的工具使用同一种语言。只有我们的工具才能调用的转换器对真实项目没有用处 |
| 构建与热重载的结果驱动 dui（2026-12-25 决定） | dui 显示开发者已在运行的构建或热重载的结果。保存之后，它取得新的结果并重绘受影响的屏幕和状态，是全部而不只是应用中打开的那一个。Web 使用正在运行的开发服务器输出的 JavaScript 模块和已编译 CSS；没有服务器时使用构建产物。不为任何打包工具编写适配器：dui 像普通 Web 客户端一样，按 Web 标准（HTML、模块、CSS、fetch、WebSocket）加载服务器提供的页面，因此由服务器自己的更新客户端送达每次改动。开发服务器输出的已编译 CSS 视为已构建的 CSS。Flutter、Android 与 Compose、Apple 使用平台官方构建和热重载的输出。dui 只连接开发者启动的本地服务器或进程，自己不启动浏览器、仿真器或模拟器。源码读取与之并行：它列出屏幕、状态和代码位置，并在结果到达之前显示第一幅画面。所有平台的样式事实都在纯 crate `dui-native-map` 中成为模型，其基础层不了解任何平台。顺序为 Web、Flutter，然后是其余平台。缺少的数据由声明的数据或示例数据代替并加以标注，未知的值保持未解析。对每个平台，先证明其热重载能向另一个进程提供什么（[#1495](https://github.com/de-novo/dui/issues/1495)） | 开发者想看到改动的外观。构建结果已经包含计算后的外观。转换后的样式和实测的控件正是为绘制它而存在 |

当前默认路径与目标默认路径（可选像素校验不进入默认路径）：

```mermaid
flowchart TD
  subgraph current [Current default]
    CS[Source] --> CD[Route and type facts]
    CD --> CP[Plan cells]
    CP --> CC[Load pages in a browser to read links]
    CC --> CV[Viewer]
    CV --> CL[Live frames or HTML snapshots]
  end
  subgraph target [Target default]
    TS[Source] --> TAST[AST parse on any OS]
    TAST --> TM[Versioned model]
    TM --> TR[Approximate renderer]
    TR --> TV[Map of screens and relations]
    TV --> TSlot[Toggle slots, state, and list counts]
    TSlot --> TR
    Watch[File watcher] --> TAST
    TM --> TF[Figma export after v0.3.0]
  end
  subgraph opt [Optional pixel verification]
    TM --> OJ[Render job]
    OJ --> OW[Web]
    OJ --> OA[Android]
    OJ --> OI[iOS]
    OJ --> OD[Desktop]
    OW --> OE[Frame and fidelity]
    OA --> OE
    OI --> OE
    OD --> OE
  end
```

阶段与完成标准见[默认流水线](roadmap.md#default-pipeline)。

## 5. Monorepo 布局

目标布局是一个**多语言 monorepo**：Rust 用 Cargo 工作区，TypeScript 部分用 pnpm 工作区，另有数据、fixture、文档和工具。在此规划中，`stacks.toml` 将记录适配器与规则包的映射。[当前能力表](supported-frameworks.md)链接到仓库中的实现和检查。

当前 npm 包的版本在 [dependency-catalog.json](../../dependency-catalog.json) 中修改，然后运行 `npm run deps:sync`。CI 运行 `npm run deps:check` 检查清单和锁文件。Rust crate 从根目录的 `[workspace.dependencies]` 继承版本要求。该目录管理 dui 自身及测试项目的依赖。支持基线在发布时单独确定。

```text
dui/
├── Cargo.toml                 # Cargo workspace root: members, [workspace.lints], shared versions
├── clippy.toml                # disallowed methods / types for the core (§6.2)
├── dependency-catalog.json    # exact npm versions for tooling, apps and fixtures
├── pnpm-workspace.yaml        # JS workspace: packages/*, apps/*
├── package.json
├── stacks.toml                # single source of truth: supported stacks, baselines, adapter + pack mapping
├── renovate.json              # config for the external Renovate service
├── crates/
│   ├── dui-core/              # pure functional core
│   │   └── src/
│   │       ├── model/         # immutable IR, newtypes, ADTs, typestate cells
│   │       ├── pipeline/      # queries → facts → model → plan → jobs → verify → coverage
│   │       ├── rules/         # RulePack parsing (TryFrom) + symbol matching
│   │       ├── session/       # Decider: Command, Event, Effect, SessionState, decide, evolve
│   │       └── hash.rs        # canonical content hashing, ordering helpers
│   ├── dui-css/               # pure CSS parsing, values and cascade evidence tables
│   ├── dui-built-css/         # imperative built-CSS artifact discovery, ordering evidence and cascade assembly
│   ├── dui-ports/             # TypeOracle, Host, Renderer + typed request / response contracts
│   ├── dui-app/               # imperative shell: Effect interpreter, content-hash cache, store, shared CLI / MCP use cases
│   ├── dui-cli/               # the only binary `dui`: composition root, CLI, MCP server, embedded canvas server
│   └── adapters/
│       ├── dui-lang-ts/       # TS 7 TypeOracle (talks to packages/ts-sidecar) + oxc parsing / injection
│       ├── dui-host-vite/     # Vite dev-server Host
│       └── dui-render-chromium/ # Chromium over CDP Renderer (chromiumoxide)
├── packages/
│   ├── ts-sidecar/            # Node sidecar on the project's own TS 7 (typed JSON over stdio)
│   └── schemas/               # shared JSON Schemas (IR, results, sidecar protocol) for Rust and TS
├── apps/
│   └── desktop/               # native GPUI viewer (`dui desktop`); the browser build is `adapters/render-gpui`
├── rules/
│   ├── schema/rule-pack.v1.schema.json
│   └── packs/                 # react.json, tanstack-query.json, zod.json, …
├── fixtures/                  # one golden fixture per stack + insta snapshots
├── docs/                      # en (source of truth) / zh-CN / ko
└── xtask/                     # repo tooling (Rust): generation and boundary checks (§6.2)
```

| 单元 | 职责 | 可依赖（工作区内） |
|---|---|---|
| `dui-core` | 纯函数式核心：`model`、`pipeline`、`rules`、`session`、`hash` | 无 |
| `dui-css` | 纯 CSS 样式表解析、值解析、级联证据表构建和多文件合并；无 I/O、时钟或随机性 | `dui-core` |
| `dui-built-css` | Web 输入共享的构建输出样式表发现、顺序证据、文件读取和级联模型装配 | `dui-core`、`dui-css` |
| `dui-ports` | 3 个端口 trait + 有类型契约（`TypeQuery`、`CompilerAnswers`、`DevBuild`、`Target`、`RenderJob`、`Observation`、`PortResult`） | `dui-core` |
| `crates/adapters/*` | 每个实现一个具体端口 | `dui-ports`、`dui-core`（类型）—— **绝不依赖其他适配器** |
| `dui-lang-typescript`、`dui-lang-html` | 无浏览器语言/源模型适配器；共享事实放入 `dui-core`，共享 CSS 证据放入 `dui-css` 和 `dui-built-css`，绝不放入另一个语言适配器 | `dui-core`、`dui-ports`、`dui-css`、`dui-built-css` —— **绝不依赖其他适配器** |
| `dui-app` | Effect 解释器、缓存、存储、CLI 与 MCP 共用的用例；只面向端口 trait 工作 | `dui-core`、`dui-ports` —— **不依赖具体适配器** |
| `dui-cli` | 唯一的二进制 `dui`；装配具体适配器（组合根）；CLI（JSON 输出、稳定退出码、无交互提问）、MCP 服务器、内嵌画布服务器 | 以上全部 |
| `xtask` | 从 `stacks.toml` 生成三语言框架表和 CI 矩阵；强制依赖边界和许可证允许列表 | 不链接进 `dui` |
| `packages/ts-sidecar` | 用项目自己的官方 `typescript` 7 回答类型查询 | `packages/schemas` |
| `adapters/render-gpui`、`apps/desktop` | 供人查看的 GPUI 查看器（WebAssembly 与原生），只读取模型；格子评论通过 MCP 回到 AI | `dui-core`、`dui-layout` |

新技术栈遵循同样的形态：新语言增加 `crates/adapters/dui-lang-<x>`；新开发服务器增加 `dui-host-<x>`；新渲染器增加 `dui-render-<x>`；大多数框架和库只增加 `rules/packs/<x>.json` + 一个 fixture + 一个 `stacks.toml` 条目。

`stacks.toml` 中的 `[[stack]]` 条目还可以声明可选的 `[stack.build_config]` 表，列出构建配置文件名（`files`）以及用于读取声明项目、默认项目、构建目标、选项/配置、要跳过的项目类型（`excluded_project_types`）、构建器 schema（`builder_paths`、`builder_manifest_keys`）、客户端输出路径（`output_path`、`output_base_path`、`client_output_keys`）、HTML 壳（`index_path`、`index_input_path`、`index_output_path`，以及配置和构建器 schema 都未指定输出文件时使用的 `index_output_default`；三者都没有时壳保持未解析）、全局初始化模块（`setup_modules_path`）和区域设置（`i18n_path`、`source_locale_path`、`source_locale_code_path`、`locales_path`、`localize_path`）的 JSON 路径。CLI 和路由清单适配器通用地读取这份数据表，而不在代码中硬编码框架配置文件名或 JSON 结构。

## 6. 依赖方向与强制检查

### 6.1 方向

```mermaid
flowchart BT
  core[dui-core]
  css[dui-css] --> core
  builtcss[dui-built-css] --> css
  builtcss --> core
  ports[dui-ports] --> core
  lts[dui-lang-typescript] --> builtcss
  lts --> css
  lts --> core
  lhtml[dui-lang-html] --> css
  lhtml --> core
  hv[dui-host-vite] --> ports
  rc[dui-render-chromium] --> ports
  app[dui-app] --> ports
  app --> core
  cli[dui-cli] --> app
  cli --> builtcss
  cli --> lts
  cli --> lhtml
  cli --> hv
  cli --> rc
```

箭头从使用方指向提供方。适配器之间没有箭头。只有 `dui-cli` 知道具体适配器。

维护者决定（2026-12-03）：`dui-css` 是核心级共享库，不是适配器。TypeScript 与静态 HTML Web 适配器必须使用同一个 CSS 解析器和级联证据实现，否则每一项 CSS 改进都会在 Web 输入之间分叉。JSX/TSX 或 HTML 源证据仍留在语言适配器中。构建输出发现和文件读取放在命令式 `dui-built-css` shell crate 中，使非 Rust Web 提取器也能接收相同证据；版本化级联证据的求值仍留在 `dui-expand` 中。

### 6.2 自动检查（任何违规都会让 CI 失败）

1. **工作区 lint**：所有地方禁止 `unwrap_used` 和 `wildcard_enum_match_arm`；`dui-core` 中禁止 `iter_over_hash_type`。
2. **核心纯度**：`clippy.toml` 的 `disallowed-methods` / `disallowed-types` 在 `dui-core` 中屏蔽 `std::fs`、`std::net`、`std::process`、`std::env`、`SystemTime::now`、`Instant::now` 等。
3. **依赖图**（`npm run check:deps`，读取 `cargo metadata`）：
   - `dui-core` 没有工作区依赖，也没有 async / I/O crate（如异步运行时、HTTP、进程、文件监听类 crate）——按纯 crate 允许列表检查；
   - `dui-css` 在工作区内只依赖 `dui-core`，只允许纯解析/哈希直接依赖，并且不使用文件系统、网络、进程、环境、时钟或随机性 API；
   - `dui-built-css` 在工作区内只依赖 `dui-core` 和 `dui-css`；它是构建样式表证据的命令式文件系统 shell，不替代纯解析器；
   - `dui-ports` 在工作区内只依赖 `dui-core`；
   - 每个适配器在工作区内只依赖 `dui-ports` / `dui-core`；语言适配器还可以依赖 `dui-css` 和 `dui-built-css`；
   - `dui-app` 不依赖任何适配器；
   - 只有 `dui-cli` 产出二进制文件。
4. **许可证**（`npm run check:licenses`，2026-12-18 决定，[#1502](https://github.com/de-novo/dui/issues/1502)、[#1503](https://github.com/de-novo/dui/issues/1503)）：对 `fixtures/` 和 `examples/` 之外每个已提交的 Cargo 工作区，按 dui 或其渲染器构建的每个平台（x86_64 和 aarch64 上的 macOS、Linux、Windows，以及 `wasm32-unknown-unknown`）读取 `cargo metadata --filter-platform`，并检查 `fixtures/` 和 `examples/` 之外每个已提交 `package-lock.json` 中已安装的所有生产与开发依赖包。直接和传递依赖必须是 MIT、Apache-2.0、BSD-2-Clause / BSD-3-Clause、ISC、Zlib、Unicode-3.0、CC0-1.0 或 0BSD。Rust 例外仅适用于未经修改的 crates.io 副本：`option-ext`（MPL-2.0）由 GPUI 字体加载和 gpui-kit 资源经 `dirs-sys` 在运行时使用；`cbindgen`（MPL-2.0）是 GPUI 构建脚本依赖，不得在运行时可达。未使用的必需例外会让检查失败。npm 例外仅适用于未经修改的 npmjs 仓库副本：允许 Vite 和 Tailwind 为处理 CSS 而作为开发依赖间接安装 `lightningcss`（MPL-2.0）及其官方平台二进制包（`lightningcss-*`），并检查其不出现在运行时依赖、浏览器资源、`crates/dui/build.rs` 和发布归档（`scripts/package-release.mts`）中；以及仅限根目录 lockfile 中作为 `jsdom` 传递开发依赖的 `lru-cache`（BlueOak-1.0.0）。其他依赖仍须遵守允许列表。同样的仅限构建规则也适用于未经修改的 BlueOak-1.0.0 包 `sax`、`lru-cache` 和 `common-ancestor-path`，它们是 `site/` 中 Astro 构建的传递开发依赖（2026-12-24 决定）。可选依赖 `sharp` 会安装 LGPL 二进制文件，因此 `site/` 用一个空的本地包替代它。
5. **生成文件是最新的**：`cargo xtask gen` 的输出（三语言框架表、CI 矩阵）必须与提交的文件一致。
6. **Fixture**：`stacks.toml` 的每个条目都有 fixture 和经过审查的快照。
7. **Web 和工具源码**：Oxlint 检查 TypeScript、React 钩子与 JSX 无障碍规则。Oxfmt 检查 TypeScript 和 CSS 格式。本地和 PR 均运行 `npm run check:style`，使用 `npm run format` 应用格式。
8. **Rust 工作区测试**（`Rust workspace tests` 工作流）：当 Rust crate，或其构建脚本、`include_str!`/`include_bytes!`、测试读取的仓库输入（`Cargo.toml`、`Cargo.lock`、`crates/**`、`adapters/**`、`fixtures/**`、`packages/**`、`rules/**`、`schemas/**`、`scripts/source-preview.mts`、`stacks.toml`、`package.json`、`package-lock.json`、或该工作流本身）变化时，`ubuntu-latest` 任务先安装 Node.js 以及根目录和 `fixtures/large-router` 的 npm 依赖（`npm ci`、`npm ci --prefix fixtures/large-router`），然后用三个并行任务运行工作区测试：`browserless_expand_cli` 测试二进制、`dui` crate 的其余目标、其他所有 crate。三者合起来等同于 `cargo test --locked --workspace`，同名检查只有在三者全部通过时才通过。由于 `dui` 依赖其他工作区 crate，这个全工作区运行确保任何工作区 crate 变化时都会覆盖 `dui` crate 的每个测试目标。Rust 构建产物由 `Swatinem/rust-cache` 缓存，每个任务的超时时间为 30 分钟。

### 6.3 项目设计检查

调用者通过 `dui audit RUN_DIR --design MANIFEST` 显式指定可信配置后，CLI 才会执行项目代码。在捕获配置中加入以下字段。

```json
{ "designSpec": "./tokens.json", "plugins": ["./token-check.mjs"] }
```

所有路径均在配置文件所在目录内解析。CLI 对每个拥有非空渲染树且已验证的单元按配置顺序调用插件。它使用 Node.js 执行 `.mjs` 文件，直接调用其他可执行文件。插件以调用者的本地权限运行，从标准输入读取一个 JSON 对象，向标准输出写入一个 JSON 对象。

- 输入字段为 `version`（1）、`index`（从 0 开始的单元序号）、`path`、`width`、`state`、`locale`、`scenario`、`renderTree`、`keyboard`、`dismissal` 和 `designSpec`。`keyboard` 是网页界面的 Tab 遍历记录（每个焦点停留都要一次浏览器往返，因此仅在清单设置 `"keyboardEvidence": true` 或 `DUI_KEYBOARD_EVIDENCE=1` 时记录）：键盘目标、每个焦点停留处是否绘制了焦点指示，以及遍历是否回到起点。`dismissal` 记录真实的 Escape 按键是否关闭了浮层并把焦点还给触发元素。标签和矩形相同的页眉触发元素在一次运行中由每个截图浏览器在每个宽度只打开一次，之后的界面复用该浮层（包括其 `dismissal`），并标记为 `"probe": "reused"`。在 Vite 项目中由编译器查找对话框，不点击任何元素。Radix `Dialog`/`AlertDialog`/`Popover` 根、React Native `Modal`、原生 `<dialog open={…}>` 以及带 `open`/`isOpen` 属性的组件会成为 `overlay` 事实。主机让该属性经过探针传递，因此截图时可以把对话框设为打开。首个渲染它的界面会为每个对话框在每次运行中生成一个打开状态。该截图成为带有事实源码位置和 `overlay.method: "compiler"` 的 `<path>#overlay:<slug>` 节点。运行时触发探测只用于没有编译器事实的项目（`static`、`url`、`command` 主机）。报告中的 `overlayDiscovery` 说明使用了哪种方式，以及声明、渲染和截取的对话框数量。缺少相应证据时为 `null`。规范包含配置中的 `path` 和 `content`。`.json` 文件解析为 JSON，`DESIGN.md` 等文件按 UTF-8 文本读取。
- 输出包括 `findings` 和可选的原因列表 `unverified`。每条发现包含 `rule`、`severity`（`info`、`warning` 或 `error`）、`nodeId`、`rect`、`summary`、`measured`、`expected` 和可选的 `specRef`。节点 ID 和矩形必须匹配同一捕获节点。
- 覆盖率报告的 `designAudit` 包含单元位置和插件路径。检查通过返回 0；有发现或缺少证据返回 5；配置无效返回 2；插件失败、响应无效或插件超时 30 秒返回 3。

[示例检查器](../../examples/design-audit/token-check.mjs) 从[项目规范](../../examples/design-audit/tokens.json)读取标签、计算样式属性和设计令牌。它接受计算样式字符串以及六位 sRGB 十六进制颜色。

```sh
dui run examples/design-audit examples/design-audit/dui.json ./capture
dui audit ./capture --design examples/design-audit/dui.json
```

## 7. M0 和 M1 验收标准

**M0 —— 用手选状态证明真实的渲染路径。** 一个 obora-web 审阅界面，在 obora 满足 TS 7 基线之后。

1. 单个 `dui` 二进制把 5 个手选状态在 3 种宽度下渲染：15 个不同的格子 ID 和 15 张图片。
2. 至少一个本地状态通过 oxc 从外部注入，并读回其实际值且一致。证明 CDP Fetch 对选定的请求返回了模拟响应。
3. 注入后的开发构建通过项目的官方 `tsc` 检查，生产构建中 `__dui` 出现 0 次。在注入失败的测试中，计划的格子 ID 一个都不消失。

**M1 —— 为同一界面自动计算状态和覆盖率。**

1. 从 React、TanStack Router、TanStack Query 和 zod 的 fixture 中自动提取界面、槽、代表值和目标分支。原始 import、别名和重新导出必须产生相同的事实。至少一个用例从官方稳定版 TS 获得真实类型答复。仅靠 beta API 或 AI 推断不能通过此标准。
2. 在相同的快照、编译器答复、规则包、推断输入和预算下，即使执行顺序改变，事实、IR、计划和格子 ID 也完全相同。用 `insta` 快照检查；`proptest` 检查预算遵守情况以及未覆盖的有效值对是否被报告。
3. 对审阅界面，JSON 输出分别给出**已执行目标分支 / 全部目标分支**和**已验证格子 / 已捕获可渲染格子**，并附上运行时在分母之外发现的分支、未捕获与捕获后未验证列表和无法渲染的原因。补全循环在没有改进或达到配置上限时停止。
4. 对相同输入，CLI 和 MCP 返回相同的计划和判定。

可复现的 M1 门禁输入、执行命令与已验证输出记录在 [M1 验收门禁](m1-gates.md)（`npm run check:m1`）。

发行顺序见[路线图](roadmap.md)，v0.0.2 的实现遵循 [Web 查看器架构](web-viewer.md)。

## 8. 剩余风险

1. TS 7 稳定版能提供多少结构化类型信息 `未确认`。M0 在 fixture 上测试符号 / 类型查询；未回答的查询保持 `Unknown`。
2. 分析器遗漏的分支也可能不出现在格子覆盖率中。从 M1 起与运行时分支列表比较，并单独报告分母之外的分支。
3. GPUI 的捕获和语义树访问 `未确认`。M2 在 pippip 界面上测试两者；已捕获但语义断言无法检查的格子保持 `未验证`。
