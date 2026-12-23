# dui 路线图 · 用 UI 地图评审应用

[English](../en/roadmap.md) · [한국어](../ko/roadmap.md) · 简体中文

> **部分过期**：英文版已加入"执行构建后的 JS，不再模拟"决定（2026-12-04，#762）以及构建后服务器输出执行扩展（2026-12-07，#875/#905）；本译文尚未更新。请以英文为准。
>
> 2026-12-18：英文版新增决定：模型样式词汇是各平台屏幕可见概念的并集，而非共同子集；模型尚无法表达的胜出声明保留在 `unmodeledStyle` 中作为受跟踪的缺口，不会按原文直接应用（#1491）。本译文尚未同步。
> 2026-12-18：英文版新增决定：原生技术栈也以无需模拟器的官方工具链执行为目标（#1495）。本译文尚未同步。

## 目标

dui 的目标是让产品策划、设计师和 QA 看到用户实际会看到的界面，并在代码变化后立刻看到结果。直接评审即将交付的代码可以减少设计、开发与验收之间的往返，并加快对 AI 生成改动的反馈。

<a id="never"></a>

**绝不做的事。** `dui map`、`dui open`、热重载和绘制卡片的默认路径不得启动 Chromium 或其他高内存渲染器：禁止无头浏览器、实时浏览器会话、仿真器或模拟器。重型渲染器只允许作为显式选择的像素校验（`--capture`、`dui run` 或渲染机器）。它们绝不能作为填补卡片的回退路径。同一规则见 [AGENTS.md](../../AGENTS.md#never) 和[架构 §3](architecture.md#never-default-path)。

**当前重点。** 先闭环：从代码生成地图，再把 UI 修改写回同一份代码（v0.3.0 规划的基于代码的画布）。更广的平台支持和打包工作可以稍后进行。默认路径是将源码解析为抽象语法树，再组装为带版本的模型，并由 dui 自己的近似渲染器绘制，无需浏览器或平台构建（[决定](architecture.md#4-已确定的决定2026-11-20)）。截图仅作为可选的像素校验保留。

[2026-12-12 · #1036](https://github.com/de-novo/dui/issues/1036) 预览源码地图中的一个字面量，明确执行应用操作后，从磁盘重新生成地图，确认修改已持久化。实时会话的 `save` 只归档证据。

dui 把应用实际渲染的页面连成一张地图，便于从头到尾评审一项任务。节点代表页面，展开后可查看状态和视口宽度。连接线记录哪个操作会进入下一个页面或状态。

**在手机上取消订单后，用户会回到哪里？** 评审者从订单详情进入确认页，再查看操作后的页面。如果完成提示或下一步操作不够清楚，就在对应位置留言。AI 修改代码后，评审者回到地图上的同一位置，对比两个工作树。这是 dui 要实现的评审流程。

用 `dui map .` 捕获提货看板，检查对话框、比较标题改动，并在原生桌面端打开同一次运行。[运行 Dispatch 示例](../../examples/dispatch/README.zh-CN.md)

## v0.0.1 · 截图基线已完成

Chromium 结合项目类型和模拟数据渲染应用。本地画廊按状态和宽度展示截图，历史查看器按项目、分支和工作树比较 `~/.dui/` 中的记录。npmgraph 示例从一个入口地址发现搜索页，在两个宽度下验证两个页面，共四个格子。 [运行示例](../../examples/npmgraph/README.md)

M0 审核页面的五种状态在 375、768 和 1280 px 下全部通过验证，共生成 15 张不同的 PNG。检查涵盖对话框的实际打开状态、拦截的响应正文以及生产构建的客户端和服务端产物。Chromium 断开连接后，报告仍保留全部 15 个格子的 ID。

“已验证”表示观测到的状态通过了相应检查。布局和文案是否自然、下一步是否清晰，由评审者判断。后续版本将这些页面和证据组织成一张可评审的地图。

## v0.0.2

**从地图打开页面，检查运行中的状态。** 每个已发现的页面对应一个节点，展开即可选择状态和宽度并进入实时网页。同一页面有两个菜单时，AI 应能打开其中一个、查看内容并关闭它，另一个菜单保持原状。

[Web 查看器技术栈与交互规则](design-v0.md#web-viewer) · [Web 查看器架构](web-viewer.md)

| 工作 | 验收依据 |
| --- | --- |
| [页面地图](https://github.com/de-novo/dui/issues/7) | 在 npmgraph 上显示两个页面节点，各有两个宽度。在概览与实时查看之间切换时保留所选页面。主页链接标明发现依据。 |
| [查询元素状态](https://github.com/de-novo/dui/issues/1) | 用布尔值和枚举进行验证。CLI 和 MCP 返回所属组件、实例、源码位置、类型、当前值以及是否可编辑。目标不明确或值无效时返回原因并保留原状态。 |
| [实时渲染](https://github.com/de-novo/dui/issues/2) | 仅启动一次宿主和浏览器。设置和恢复状态后，同时检查读回的值以及 DOM 或无障碍树中的可见结果。 |
| [修改延迟和捕获](https://github.com/de-novo/dui/issues/3) | 在同一会话中连续修改 30 次，以毫秒记录从收到请求到确认画面变化的 p50 和 p95。单独记录冷启动时间。修改期间宿主重建和浏览器重启均为 0 次。将选定状态及其证据保存到 `~/.dui/`。 |
| [领域模型](https://github.com/de-novo/dui/issues/9) | 用图表记录每个实体的 ID、字段和可变性。核心类型放在 `dui-core`，不依赖存储，覆盖地图、已保存捕获、缓存和评论。 |
| [SQLite 存储](https://github.com/de-novo/dui/issues/10) | 通过 Drizzle 迁移将元数据存入 SQLite，图片按内容哈希存为文件，并无损导入现有 `~/.dui/` 历史。表结构需便于日后用于远程 Postgres 服务器，同步走 API。 |
| [多语言捕获](https://github.com/de-novo/dui/issues/12) | 按应用支持的每种语言捕获页面，标出缺失翻译和溢出文本。 |
| [M1 覆盖率](https://github.com/de-novo/dui/issues/4) | 通过已有的确定性规划和覆盖率验收。比较 CLI 和 MCP 的结果，为每个未验证的格子记录缺失的证据。 [M1 验收条件](architecture.md) |

首次基准测试会记录设备和测试项目，得出延迟基线。跨项目的延迟目标在测量后确定。

## v0.0.3

**在地图中评审原生页面。** 在给定宽度下，用两种有类型的状态渲染一个真实的 GPUI 页面。复用网页会话的查询、设置、读回和恢复操作。随图片记录操作系统、渲染器和工具链。值一致且有独立的界面语义证据才能标记为已验证。缺少语义证据则保留为未验证。缺少渲染环境则标记为无法渲染并说明原因。

基线已在 `fixtures/gpui-kit` 上验证（`gpui-kit 0.10.0`、`gpui-pre 0.3.12`、`rustc 1.100.0`、macOS Metal 离屏渲染 480 px，通过 AccessKit / `TestQueryExt` 提供 `elementTreeAvailable: true`，缺少渲染环境时报告 `unrenderable` 与 `no-render-env`）。运行 `npm run check:gpui` 可复现。共享 `dui live` / MCP `live` 协议下的原生实时会话 30 次热编辑也已验证（**p50 3.65 ms / p95 4.23 ms**，宿主重建 0 次，原生重启 0 次，第二个视图实例独立状态保持不变，缺少语义证据时报告 `unverified` 与 `missing-semantic-evidence`）。运行 `npm run check:gpui-live` 可复现。

实施任务 · [#5](https://github.com/de-novo/dui/issues/5) · [#6](https://github.com/de-novo/dui/issues/6)

**只渲染有变化的部分。** 输入未变的格子复用已存结果，每张图片只存一次（[缓存](https://github.com/de-novo/dui/issues/8)）。比较两次捕获时只列出有变化的格子（[差异](https://github.com/de-novo/dui/issues/11)）。

## 后续里程碑

当前已有本地网页 URL 捕获、原生路由发现及部分运行时的界面捕获，各项范围见[能力表](supported-frameworks.md)。后续平台和打包工作根据上述目标安排。预编译二进制和 Homebrew（[#176](https://github.com/de-novo/dui/issues/176)）等打包工作等到产品稳定后再做。符合目标的下一步，是把 UI 修改写回代码（v0.3.0）。

| 版本 | 目标 |
| --- | --- |
| v0.0.4 | 沿操作在页面或状态之间移动。每条边标明依据来自代码提取、推断或重放验证。从初始状态重放并确认到达目标后，才将边标记为已验证（[#31](https://github.com/de-novo/dui/issues/31)，`dui transitions` / MCP `transitions`，`npm run check:transitions`）。 |
| v0.0.5 | 在 GPUI 和 gpui-kit 桌面查看器（`apps/desktop`、`dui desktop`，[#40](https://github.com/de-novo/dui/issues/40)，`npm run check:desktop`）中打开项目地图。评审者可在页面、状态、宽度或转换上留言。AI 通过 MCP 读取位置，评审者在修改后的工作树中回到同一位置，对比修改前后（[#38](https://github.com/de-novo/dui/issues/38)，`dui comment` / MCP `comment_*` / 查看器 `/api/comments`，`npm run check:comments`）。 |
| v0.0.6 | 在参考页面上测量 99% 覆盖率目标，公布已验证和可渲染格子数、遗漏分支及原因。在对应页面保留尚未解决的评审意见（[#44](https://github.com/de-novo/dui/issues/44)，`dui audit` / MCP `audit` / 查看器 `/api/audit`，`npm run check:audit`）。 |
| v0.0.7 | Priority 2 声明式规则包（Zustand 5、Redux Toolkit 2、Jotai 3、XState 5、React Hook Form 7、valibot 1、React Router 8、TanStack Start 1）、可选 `hybrid`/`live` 真实 API 模式（只读保护）、分支对比（`dui diff --base main`）、带动态 ID 折叠（`/orders/:id`）的无环多跳 BFS、贪心成对覆盖数组、`<select>` 真实选项发现、视觉变化佐证（`visualWitness`）、2D 画布内联对比（`元素` 渲染树 Diff + 惰性 `像素` 回退）以及常规运行 `linksTo` 连线（[#56](https://github.com/de-novo/dui/issues/56)、[#63](https://github.com/de-novo/dui/issues/63)、[#66](https://github.com/de-novo/dui/issues/66)、[#70](https://github.com/de-novo/dui/issues/70)、[#74](https://github.com/de-novo/dui/issues/74)、[#76](https://github.com/de-novo/dui/issues/76)、[#80](https://github.com/de-novo/dui/issues/80)、[#82](https://github.com/de-novo/dui/issues/82)、[#84](https://github.com/de-novo/dui/issues/84)、[#86](https://github.com/de-novo/dui/issues/86)、[#88](https://github.com/de-novo/dui/issues/88)）。 |
| v0.0.8 | **多平台抽象层与通用 Web · TUI。** 固定 `SurfaceRegistry`、`NoopOracle` 与统一的 `RenderNodeSnapshot` 中间表示，使新增平台只需实现单个适配器而不重复缓存、SQLite、Diff 或画布代码（[#99](https://github.com/de-novo/dui/issues/99)）。交付支持任意 HTML/JS 应用的 Universal Web 宿主（`static` / `url` / `command`，[#100](https://github.com/de-novo/dui/issues/100)）与 Universal TUI 适配器（`pty` + VT100 单元网格 → `RenderNodeSnapshot` + 等宽 PNG，[#101](https://github.com/de-novo/dui/issues/101)）。 |
| v0.0.9 | **Android · 桌面 · 设计缺陷检测与开发者工具级元素检查器。** 新增 Android 适配器（`adb screencap` + `uiautomator`/Semantics → `RenderNodeSnapshot`，[#102](https://github.com/de-novo/dui/issues/102)）、Electron 45 宿主 + GPUI AccessKit 渲染树 Diff（[#103](https://github.com/de-novo/dui/issues/103)）、Radix UI / shadcn 规则包 + Next.js 16 宿主（[#104](https://github.com/de-novo/dui/issues/104)）、多标签页并行捕获 + 基于 `renderTree` 的自动设计缺陷与无障碍诊断（溢出、重叠、文本截断、对比度不足、触控目标过小、间距与对齐偏差——人类在画布上直观查看，AI 通过 CLI/MCP 获取结构化 JSON，[#105](https://github.com/de-novo/dui/issues/105)），以及在画布上查看任意元素属性、宽高、外边距、内边距与间距标尺的开发者工具级元素检查器（[#106](https://github.com/de-novo/dui/issues/106)）。 |
| v0.1.0 | **跨平台移动端捕获与编译器预言机基础。** 新增 iOS Simulator（`xcrun simctl` + XCUI）捕获、通用认证会话（`storageState.json` / `POST authFlow`）、PR Markdown Diff 输出、React Native / Expo Router / Ink `tsc` 规则包、共享编译器预言机 IR 与 6 个官方工具链探测（`dui toolchains`：`tsc`、`rustc`、`go`、`swiftc`、`kotlinc`、`dart`）。 |
| v0.2.0 | **框架无关路由树、全页真实比例节点、模态框自动捕获与客观事实核心。** 按页面完整高度（含嵌套滚动容器）捕获并按真实宽高比排列画布与桌面节点（[#147](https://github.com/de-novo/dui/issues/147)），通过 WAI-ARIA 导航展开与官方编译器路由注册表实现框架无关路由树发现、零配置 `dui scan` 与多宿主 `dui map`（[#149](https://github.com/de-novo/dui/issues/149)、[#153](https://github.com/de-novo/dui/issues/153)），对齐 GPUI 桌面原生 macOS `TitleBar` 与避障走廊连线（[#155](https://github.com/de-novo/dui/issues/155)、[#159](https://github.com/de-novo/dui/issues/159)），基于 WAI-ARIA 自动捕获模态框/抽屉并以子叠加层节点展示（[#157](https://github.com/de-novo/dui/issues/157)），并移除硬编码的全局设计缺陷启发式规则与过早的 iframe 实时挂载，使 `dui` 严格报告客观渲染证据（[#163](https://github.com/de-novo/dui/issues/163)、[#169](https://github.com/de-novo/dui/issues/169)）。 |
| v0.3.0 | **插件化设计系统一致性校验（`DESIGN.md` / 插件）与基于代码的画布渲染。** 保持 `dui-core` 严格输出客观事实，在 `dui.json` 中提供可选插件架构接入自有 `DESIGN.md`、W3C Design Tokens 或自定义审计插件（[#167](https://github.com/de-novo/dui/issues/167)）。画布的默认画面是 dui 近似渲染器根据带版本模型绘制的结果，而不是位图截图。该渲染器是置于小型接口之后的最小 TypeScript/DOM 实现，因此之后可以替换。 网页样式只来自应用编译后的 CSS（[编译层级](#compile-level)）。 |

<a id="default-pipeline"></a>

**默认流水线（2026-11-27 决定）。** 目标是屏幕及其关系的地图，而不是现场演示业务逻辑。默认路径必须能在任一操作系统上运行，且不得依赖特定渲染引擎。源码被解析为抽象语法树，再组装为带版本的 JSON 模型，并由 dui 自己的近似渲染器绘制。模型包含屏幕、组件及其 props、跳转、代码位置、数据槽位、已声明状态及其依赖的 UI 分支、列表项 schema、字段到 UI 的绑定、中立样式属性，以及保留 token 名称的 token 层（供日后映射为 Figma 变量）。仅在运行时可知的值保持为占位。评审者可以在 UI 中更改槽位、状态和列表数量，而无需运行处理函数或访问网络。保存的值集日后可以成为 Figma 变体。

<a id="compile-level"></a>

**编译层级（2026-11-30 锁定）。** v0.3.0 只在编译层级上继续。编译层级包括应用自身的 TypeScript 与打包器编译、生产网页构建、CSS 编译，以及由此产出的 JS、CSS、HTML 和 SVG 产物。网页样式只来自应用构建实际输出的 CSS，或指向该产物的 `--built-css`。类名与这份编译后 CSS 中的选择器匹配。移除特定库专用的样式、类名和图标解析器（[#530](https://github.com/de-novo/dui/issues/530)），也移除源 CSS 路径（`@apply`、`@theme`、`@utility`，以及被当作构建样式表读取的源 `styles.css` 或 `globals.css`）。不为其他库、源 CSS 或新的特例编写替代解析器。缺少编译后 CSS 时，样式保持 unresolved。该规则通过 [#529](https://github.com/de-novo/dui/issues/529) 写入文档。默认画面仍是 dui 自己的渲染器，捕获仍是可选验证，模型保持 schema 版本 1。三个生产屏幕和 66 ms 热重载目标在 [#502](https://github.com/de-novo/dui/issues/502) 中验证。

一种新语言只需要一个适配器，把它映射到该模型：布局元素、已声明状态与数据、导航，以及样式语法。模型、近似渲染器、热重载和 Figma 导出均可复用。

引擎以准确绘制基本单元为目标。固定网页用例用于诊断共享引擎改动的效果。 评估 Taffy 或 Yoga 的布局能力、满足依赖政策的 CSS 解析与层叠库，以及实际字体引擎的文本测量。按引擎提交 PR，记录前后视觉通过率、保存后可见更新数、中位数和 p95，并附桌面和移动截图。随后将固定提交的应用及 SwiftUI、Compose 示例与对应平台的实际结果比较。

dui 自有的跨平台构建与热重载系统将源码转换为共享模型，无需 Vite 或 Next.js 开发服务器。各框架通过薄适配层输出盒、布局、文本、样式和图像。引擎的目标是使这些基本单元与用户实际所见一致。网页以 Chrome 为基准，原生应用以实际平台为基准。先记录差异，再提出容差。无法解析的输入保留来源和未解析状态。

<a id="swappable-renderers"></a>

**渲染器可替换。** 可长期保留的资产是 AST 提取和带版本的模型。渲染器只读取该模型，不包含模型或业务逻辑，因此可以在不改动提取器或 schema 的情况下替换渲染器。

**样式与设计 token。** 中立样式属性为 spacing、color、typography、radius、size 和 layout。每个适配器把自己的样式语法映射到这些属性，并把 token 名称保留在 token 层。

- 已证明的源码事实、内联样式和标准 CSS declaration 可直接映射。
- 在 Web 上，样式值只能来自 compiled 或 built CSS artifact。源 CSS 不是构建后的样式表。
- 运行时 class 列表和其他 runtime-computed 值来自在 #762 的无浏览器运行时中执行应用构建后的 client JS。任何样式库都没有 parser、palette 或 special case；未证明的值保持 unresolved。

未能解析的样式保持为占位。不得通过启动浏览器来填充。

截图、HTML 快照、实时浏览器会话，以及模拟器或仿真器录制，仅作为可选的像素校验保留。它们不再是默认地图，也不是用来填补卡片的回退路径，也不是 Figma 导出或代码修改的中间格式。第一种语言是 TypeScript/TSX，然后是可在任一操作系统上运行的 Swift syntax only。编译器索引或类型检查器是可选的精度增强，不是卡片出现的前提。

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

**通向默认流水线的阶段。**

| 阶段 | 时间 | 目标 | 完成标准 |
| --- | --- | --- | --- |
| 1. Schema | v0.2.x | 将屏幕、组件、跳转、代码位置、槽位、已声明状态与分支、列表项 schema、字段到 UI 的绑定、中立样式属性（spacing、color、typography、radius、size、layout），以及保留 token 名称的 token 层，冻结为带版本的 JSON 模型。 | 一个包含样式属性和 token 名称的示例通过 schema 校验。已完成：[源码模型，schema 版本 1](source-model.md)。 |
| 2. Browserless default map | v0.2.x | 默认情况下 `dui map` 和 `dui open` 不再启动浏览器。`--capture` 和 `dui run` 仍用于校验。 | 无浏览器的 CI 运行能给出屏幕和跳转，且现有截图检查仍然通过。在同一示例上测量截图路径与 AST 路径的端到端地图生成时间（冷启动和增量），并记录数字。AST 默认路径必须明显更快。在测量之前不要公布目标时间。 |
| 3. AST extractors | v0.2.x–v0.3.0 | 从源码提取模型。先做 TypeScript/TSX，再做可在任一操作系统上运行的 Swift syntax only。类型检查器或编译器索引是可选项。每个适配器把布局、状态、导航和样式映射到模型。在网页上，样式来自应用编译后的 CSS（[编译层级](#compile-level)）。 | 通过默认的无浏览器 AST 路径提取每个固定的[网页 JSX/CSS 基础用例](https://github.com/de-novo/dui/issues/441)，逐项记录模型断言结果。 |
| 4. Approximate renderer | v0.3.0 | 仅根据模型绘制卡片，包括其样式属性。使用置于小型渲染器接口之后的最小 TypeScript/DOM 渲染器。标注为近似。不要把模型或业务逻辑放进渲染器。 | 在 1440×920 和 390×844 下将仅从模型绘制的卡片与 Chrome 比较。用例须在两种尺寸下通过全部必测项。公布全套通过率，首次测量后提出目标值。仅在显式验证时启动 Chrome。 |
| 5. Hot reload | v0.3.0 | 监视文件（与 Vite 同一思路），只重新解析变更部分，只补丁受影响的模型节点，再用近似渲染器重绘。跟踪 import 图，使依赖所改文件的屏幕一并更新。无需重新构建应用，也不启动浏览器。 | 从文件写入完成计时，到受影响卡片首次显示预期变化的帧为止。在两种尺寸下报告中位数、p95 和漏更新次数，并列出视觉一致性结果。 |
| 6. Slots, state, and lists | v0.3.0 | 在 UI 中切换槽位值、已声明状态和列表数量（0、1、many）。根据列表项 schema 自动生成 mock 项。隐藏或未知类型保持为占位。 | 切换 `isOpen` 或列表数量时，画面在无网络、无处理函数的情况下变化。已保存的值集会保留。 |
| 7. Optional render machine | v0.3.x | 通用校验任务：输入 surface、cell、state、size，输出 frame、render tree 和 fidelity。关于常驻渲染服务器和并发浏览器工作的议题（[#343](https://github.com/de-novo/dui/issues/343)、[#344](https://github.com/de-novo/dui/issues/344)）属于这条轨道，而不是默认地图。 | 任务运行时记录保真度。默认地图 CI 仍不使用浏览器。 |
| 8. Figma export | after v0.3.0 | 仅根据模型创建画板和变体。在可能时把 token 名称映射为 Figma 变量。 | 只读导出不需要快照。 |
| 9. GPUI viewer | 2026-12-20 已发布（[#1493](https://github.com/de-novo/dui/issues/1493)、[#1494](https://github.com/de-novo/dui/issues/1494)、[#1611](https://github.com/de-novo/dui/issues/1611)）；无头 PNG 单独跟踪 | 同一个 GPUI 应用即整个查看器（地图、卡片、侧边栏、检查器），桌面端原生运行（`apps/desktop` 中的 `dui desktop`），浏览器中以单线程 WebAssembly 运行（`adapters/render-gpui`，2026-12-18 决定，[#1493](https://github.com/de-novo/dui/issues/1493)）。仅在 `dui-layout` 计算的几何和文本位置绘制模型内容。 | 切换条件：通过许可证检查的 GPUI 0.3 升级；无需 COOP/COEP 响应头即可提供的单线程 stable-Rust Web 构建；在桌面与 Web 上绘制同一模型并记录像素差异；在 40 张卡片地图上对照 React 查看器记录包体积、标签页内存和首帧时间；验证键盘访问、焦点、韩语 IME、文本选择与查找、无障碍（必要时使用 DOM 覆盖层）、主题及两种视口；无头 PNG 输出。2026-12-20 探索结果：第 1–5 步通过，第 6 步（无头 PNG）未达成；交互式查看器切换已在 `main` 发布（`dui.sh/demo/`、落地页 `site/src/pages/index.astro`、`site/public/ko.html`、`site/public/zh-CN.html`、`dui open`、使用 `DUI_EMBED_GPUI_WASM=1` 的发行二进制、通过共享 `dui-layout` 多根几何和 GPUI 绘制器渲染 `expanded-model.json` 的 `dui desktop`，以及运行 11 个 GPUI WebAssembly 查看器验证脚本套件的 `.github/workflows/gpui-viewer.yml`），`apps/canvas` 已于 2026-12-21 删除，第 6 步（无头 PNG）单独跟踪（[结果](#gpui-spike-result)）。应用边界（2026-12-20 决定，[#1611](https://github.com/de-novo/dui/issues/1611)）：参见 [GPUI 应用边界](#gpui-app-boundary)。 |

**第 2 阶段测量（2026-11-27）。** 在一台笔记本上用发布构建端到端运行 `dui map --build-dir`，每项在同一主目录中运行两次（[#368](https://github.com/de-novo/dui/issues/368)）。对显式目标的第二次运行会重新渲染所有格子，因此截图路径从中得不到加速。文件变更后的真正增量更新属于第 5 阶段。

| 示例 | 无浏览器默认路径，第一次 / 第二次 | `--capture`，第一次 / 第二次 |
| --- | --- | --- |
| 合成静态站点，301 页，602 个格子 | 2.3 s / 2.4 s | 312 s / 325 s |
| dui 网站，4 页，8 个格子 | 0.23 s / 0.19 s | 11.3 s / 9.9 s |

**TSX 源码地图 ([#405](https://github.com/de-novo/dui/issues/405)).** Apple M1 Pro 上调试构建的 CLI 端到端耗时（毫秒），依次为全新 / 复用 dui 主目录，保留操作系统缓存。样例取每种条件下 7 次运行的中位数，其他行每种条件测量 1 次。

| 项目 | AST (ms) | HTML (ms) | `--capture` (ms) | 界面数 / 有向导航关系数，依次为 AST、HTML 和截图 |
| --- | ---: | ---: | ---: | --- |
| 添加运行环境的 source-model 样例 | 28.7 / 21.1 | 37.7 / 26.7 | 6312 / 434 | 2/2 · 1/0 · 2/2 |
| dui 画布 | 144 / 112 | 72 / 57 | 4219 / 2822 | 0/0 · 1/0 · 1/0 |
| 含 33 条路由的合成应用 | 421 / 402 | 305 / 302 | 48297 / 44951 | 33/1089 · 33/1056 · 33/1056 |

样例添加了 Vite 运行环境和静态订单。构建后的 HTML 仅包含 SPA 外壳。第二次截图从缓存恢复了 4 个格子。修改 TSX 文本后仍返回过期证据，因此该耗时仅表示输入不变时的读取成本。画布 AST 读取了 35 个文件和 37 个组件，但无法确定条件根节点。合成应用以静态链接公开所有路由，共享导航产生的 33 条自链接仅保留在 AST 图中。显式指定构建目录时，即使复用主目录也会重新渲染所有格子（画布 2 个，合成应用 66 个）。

**默认路径范围之外。** 运行业务逻辑、调用 API，或精确复现原生或 Web 像素。这些留在校验轨道。

**像素校验与渲染服务器（可选，v0.3.x）。** 常驻的官方引擎渲染服务器是可选的像素校验，而不是默认地图（[决定](architecture.md#4-已确定的决定2026-11-20)）。默认的 `dui map` 和 `dui open` 不启动浏览器。启用时，它是 `--capture`、`dui run` 以及后续其他界面的任务分发器。[#343](https://github.com/de-novo/dui/issues/343) 和 [#344](https://github.com/de-novo/dui/issues/344) 中的工作属于这条轨道。它仍可由共享的实时会话所有者进程（[#333](https://github.com/de-novo/dui/issues/333)）发展而来，但只能放在显式选择之后。

**dui 近似渲染器（v0.3.0）。** 基于代码的画布的默认画面，是 dui 近似渲染器根据带版本模型（含样式属性）绘制的结果。它是只读取已冻结模型的最小 TypeScript/DOM 实现，渲染器内不包含模型或业务逻辑，并置于小型渲染器接口之后，以便替换。不需要浏览器，也不需要平台构建。帧会标注为近似。为可选保真度而与官方引擎帧对齐，仍是校验轨道上的研究；在此之前，那些帧是校验证据，而不是默认卡片。

**Figma 导出（v0.3.0 之后）。** 在基于代码的画布闭环就位之后，把屏幕地图作为由代码生成的只读视图导出到 Figma。代码仍是唯一的事实来源。不把 Figma 中的修改写回代码；若同步回去，来源会再次分裂，因此目前不是目标。

1. **以画板导出屏幕。** 将一次 `dui map` 运行中的屏幕导出到 Figma：把带版本的模型（布局、文本和样式属性）变成可编辑图层，每个屏幕一个画板，便于在 Figma 中直接查看。在可能时，模型中的 token 名称映射为 Figma 变量。
2. **组件与变体。** 从代码读取组件信息（例如 React 组件及其 props），渲染相关的 props 组合，并创建 Figma 组件集，将 props 映射为变体属性。屏幕上对应的元素作为这些组件的实例放入。

尚待明确的问题包括：组合过多时渲染哪些组合，如何捕获 hover、disabled、focus 等状态，以及颜色和字体是否应映射为 Figma 变量或样式。

首个概念验证使用若干 obora 设计系统组件（Button、Input、Badge）和两三个 obora 屏幕。

**GPUI 查看器（2026-12-18 决定，修订 2026-11-27 的 GPUI 画布尝试）。** 同一个 GPUI 应用即整个查看器：地图、卡片、侧边栏和检查器。同一份代码在桌面上原生运行，在浏览器中以 WebAssembly 运行。应用内搜索、选择和快捷键只实现一次，由桌面端和 Web 共用。这是由用户打开的应用，而不是无头浏览器，也不改变默认地图路径的[绝不做的事](#never)规则（[#1493](https://github.com/de-novo/dui/issues/1493)）。

2026-11-27 的前提条件已经变化。GPUI 现已位于独立仓库中，版本号 0.3.0，采用 Apache-2.0 许可。其 Web 后端使用 WebGPU 绘制并回退到 WebGL2。基于 stable Rust 的单线程 Web 构建已经可行，因此 GitHub Pages 等静态托管无需跨源隔离响应头。无头渲染也已存在，单元证明和 CLI 图像或许无需屏幕截图。探索（[#1494](https://github.com/de-novo/dui/issues/1494)）中需验证的项目如下：
- Web 后端是否暴露无障碍树。如未暴露，则用 DOM 覆盖层补齐无障碍、文本选择和查找。
- 字体必须随包打包。
- Web 后端是否支持多于一个画布窗口。2026-11-27 评审时仅支持单个窗口。
- 须对照 React 查看器测量包体积和标签页内存。已公布的参考值是 Zed 的 Delta 网页打包（约 23 MB），这并非 dui 的测量值或目标。

<a id="gpui-spike-result"></a>
**GPUI 探索结果（2026-12-20 记录，[#1494](https://github.com/de-novo/dui/issues/1494)）。** 证据：[GPUI 渲染器](render-gpui.md#viewer-switch-gates)、[渲染证据](../../adapters/render-gpui/evidence/render-evidence.md)和[地图查看器测量](../../adapters/render-gpui/evidence/map-viewer.md)。

| 步骤 | 结果 |
|---|---|
| 1. 升级 | 通过。`gpui 0.3.0` + `gpui_platform 0.3.0`，且许可证审计通过。升级前后单元证明清单均为 377 个 supported。这 377 项中有 349 项严格证明在 GPUI 0.2 和 0.3 下均通过。 |
| 2. Web 构建 | 通过。单线程 stable-Rust WebAssembly：1 个非共享内存、`crossOriginIsolated=false`，无需 COOP 或 COEP 响应头即可提供。默认使用 WebGPU，并已验证 WebGL2 回退。 |
| 3. 仅模型绘制 | 几何通过。卡片仅在 `dui-layout` 盒模型和文本位置绘制。WebGPU 与 WebGL2 仅在文本抗锯齿上有差异：837 像素，390×844 下为 0.254%，1440×920 下为 0.063%。由于桌面截图使用 2× 缩放倍率，未记录桌面与 Web 的像素差异。 |
| 4. 大量卡片 | 已测量。在 40 张卡片的 City Guide 上，首帧耗时在 1440×920 下为 316 ms，在 390×844 下为 278 ms。初始资源为 7,283,805 gzip 字节（其中 WASM 占 5,457,305 字节）；React 查看器构建产物为 352,727 字节。WASM 线性内存约为 31–34 MB。未在同一张地图上测量 React 的首帧时间和内存。 |
| 5. 查看器闸门 | 在 1440×920 和 390×844 下均通过键盘与焦点、韩语 IME（搜索与评论）、文本选择与复制、查找、无障碍 DOM 覆盖层、浅色和深色主题、`?view=compare` 深层链接，以及实时 `dui open` 评论检查。 |
| 6. 无头图像 | 未达成。GPUI 0.3 仅在 `test-support` 特性下提供无头捕获，开启后会向适配器锁文件引入测试和基准测试依赖。CLI 图像和单元证明保留真实窗口捕获路径。 |

**建议：Go** — 将交互式查看器界面（`dui open` 与 `dui.sh/demo/`）切换至 GPUI 应用，第 6 步单独跟踪。第 1–5 步全部通过，且任何查看器路径都不需要无头 PNG。代价是更大的首次下载体积，以及缺少 React 内存与首帧时间的对比数据。在无需测试专用依赖的无头渲染器出现之前，CLI PNG 输出保留现有路径。

**已发布状态（2026-12-20，[#1611](https://github.com/de-novo/dui/issues/1611)）。** 单一 GPUI 查看器已在 `main` 发布：`dui.sh/demo/` 运行单线程 GPUI WebAssembly 查看器（`adapters/render-gpui`），落地页（`site/src/pages/index.astro`、`site/public/ko.html`、`site/public/zh-CN.html`）展示真实 GPUI 截图，`dui open` 在可用时默认提供 GPUI WebAssembly，发行二进制（`DUI_EMBED_GPUI_WASM=1`）嵌入 GPUI WebAssembly，`dui desktop`（`apps/desktop`）使用共享 `dui-layout` 多根几何和 GPUI 绘制器渲染 `expanded-model.json`，且 [`.github/workflows/gpui-viewer.yml`](../../.github/workflows/gpui-viewer.yml) 在 pull request 上运行 11 个 GPUI WebAssembly 查看器验证脚本套件。旧版 `apps/canvas` 已于 2026-12-21 从仓库中删除，原先使用它的 CI 工作流均改为构建 GPUI WebAssembly 查看器。无头 GPUI PNG 输出（第 6 步）仍作为单独的后续事项跟踪。

GPUI 按 `dui-layout` 计算的几何和文本位置绘制模型内容。它不会对模型内容重新排版，因为其 Web 后端通过浏览器 canvas 测量文本，而 macOS 后端通过平台文本引擎测量文本。各平台原生工具包渲染器保留为可选的验证列。

<a id="gpui-app-boundary"></a>
**GPUI 应用边界（2026-12-20 决定，[#1611](https://github.com/de-novo/dui/issues/1611)）。** 只有静态的 `dui.sh` 落地页和文档页（`site/src/pages/index.astro`、`site/public/ko.html`、`site/public/zh-CN.html`、`site/public/architecture.html`、`site/public/cli.html`、`site/public/examples.html`、`site/public/showcase.html`）保持为静态 HTML。所有交互式 dui 功能都运行在同一个 GPUI 应用上（桌面端原生运行，浏览器中以单线程 WebAssembly 运行），并按 `dui-layout` 几何位置直接绘制带版本的源模型。范围包括 `dui.sh/demo/` 展示、`dui open`、`dui desktop` 卡片、2D 屏幕地图、状态、槽位和宽度切换、元素检查器、diff 与对比、评论和搜索。已弃用并替换的目标：
- `apps/canvas` 中的旧 HTML 近似渲染器（`ApproximateModelFrame.tsx`、`directCss.ts`）及其外围的 React/DOM 地图（已于 2026-12-21 从仓库中删除）。
- 默认的捕获 PNG 卡片：`CaptureCard.tsx`、早期桌面查看器的 PNG `RenderImage` 卡片，以及 Pages 演示的 PNG 归档。

`--capture` PNG 仅作为可选的像素验证证据保留，不会填充默认卡片。无头 GPUI PNG 输出（[#1494](https://github.com/de-novo/dui/issues/1494) 第 6 步）仍作为单独的后续事项跟踪；单一查看器的决定见 [#1493](https://github.com/de-novo/dui/issues/1493)。

**托管方向。** 正在考虑类似 Sentry 的模式：核心 CLI（`dui map`、diff、本地渲染和 JSON 导出）保持开源，日后可由托管服务保存带有代码位置映射的 CI 上传、在每个 pull request 上展示界面对比、与 Figma 插件同步，并把设计评论关联回代码位置，同时提供团队权限。这只是待探索的方向，并非承诺。

**源码预览（实验性）。** 在装有 Node 26 和 Swift 6 或 Kotlin 2/JDK 的检出目录中，对受信任的本地源码运行以下任一命令。导出器将所选组件与布局、文本和布尔开关的可移植预览实现一起编译并运行。独立 HTML 可离线回放实际观察到的状态转换，并标识为源码预览。原生外观、平台服务和运行验证需要单独运行原生应用。

原型接受一个独立文件和一个无参入口。状态必须是确定性的布尔值，声明顺序须稳定。最多探索 32 个可达状态，每个状态最多 16 个开关。遇到不支持的 API 或超过上限时导出失败。独立 HTML 可在浏览器中打开，项目声明的入口也可在[屏幕地图](web-viewer.md#portable-source-map)中打开。

```sh
node scripts/source-preview.mts fixtures/source-preview/Settings.swift Settings swift.html
node scripts/source-preview.mts fixtures/source-preview/Settings.kt example.Settings compose.html
```

<a id="swiftui-screen-discovery"></a>
**SwiftUI 屏幕发现（实验性）。** 默认路径仅凭语法发现 SwiftUI 屏幕，并可在任一操作系统上运行（[决定](architecture.md#4-已确定的决定2026-11-20)）。结合官方 macOS 构建的编译器索引仍是可选的精度增强，不是卡片出现的前提。规则：`App` 的场景根（`WindowGroup`、`DocumentGroup`）为入口；`NavigationLink`、`.navigationDestination`（按值类型匹配）和 `TabView` 子视图为屏幕；`.sheet`、`.fullScreenCover`、`.popover` 内容为浮层。UIKit 通过 `UIHostingController(rootView:)` 显示的 SwiftUI 视图也是屏幕。`NavigationStack`、`NavigationView`、`Group` 包装、修饰符链和 `#if` 后缀块会被穿透。`NavigationStack` 或 `NavigationView` 根部的视图类型也是屏幕。对项目属性或函数的引用（`root`、`view(for:)`）会进入其函数体，按同样的规则读取。运行时才确定的跳转目标标为动态并附条件，或报告为限制。卡片路径为 `Target/File.swift#TypeName`。v1 中 UIKit `UIViewController` 子类只列出、不连线。项目有多个 scheme 时在 `dui.json` 中设置 `"scheme"`。检查：`npm run check:swift-map`。原生画面来自经 `dui map attach` 关联的模拟器录制，保持未验证。Linux 和 Windows 使用仅语法的默认路径。上游 fixture 为固定到某个提交的 [home-assistant/iOS](https://github.com/home-assistant/iOS)（Apache-2.0），UIKit 连线随后用 [NetNewsWire](https://github.com/Ranchero-Software/NetNewsWire)（MIT）。

## 多平台架构与演进路线

dui 面向四大界面形态——**Web**、**Desktop App**、**Mobile App（Android 与 iOS）**、**TUI**——以**客观渲染证据**与**插件化设计系统校验**为核心，兼顾**人类与 AI 双方的高可读性**：

1. **三端口设计（`TypeOracle` · `Host` · `Renderer`）**：具备官方编译器类型时提供 Level 2 深度状态覆盖；任意应用也可通过 `NoopOracle` 立即获得 Level 1 通用捕获与对比。
2. **统一 `RenderNodeSnapshot` 中间表示**：DOM、AccessKit、VT100 终端网格、Android `uiautomator`/Semantics 与 iOS `XCUI` 树均归一化为同一平台无关场景图，记录坐标、盒模型（`margin`、`padding`、`border`、`gap`）、排版、颜色与属性。
3. **单一模板方法流水线（`CaptureEngine`）**：缓存、SQLite 存储、渲染级 Diff、惰性像素 Diff、视觉变化佐证、覆盖率审计、CLI/MCP 一致性仅在共享核心与外壳实现一次。
4. **人类与 AI 双向友好**：人类在 2D 画布上通过视觉高亮、盒模型测量与 Diff 快速审阅；AI 通过 CLI/MCP 直接读取相同的 `renderTree`、尺寸指标、Diff 与评论锚点，无需从像素猜测。
5. **客观事实核心 → 插件化设计系统规范与代码级画布渲染**：核心不强加硬编码审美规则，团队可按需接入自有 `DESIGN.md`、Token 规范或自定义审计插件检测设计偏离（`v0.3.0`，[#167](https://github.com/de-novo/dui/issues/167)），后续里程碑将从位图截图演进到直接基于代码的画布渲染。

[GitHub 里程碑](https://github.com/de-novo/dui/milestones) · [变更日志](changelog.md)

[Compose 示例](../../fixtures/android-compose) 挂载同一设置行的两个独立实例。[模拟器检查](../../scripts/check-compose.mts) 在 720 和 1080 px 两种宽度下，从 dui 新采集的数据读取两个控件的名称、边界和选中状态。点击其中一行后检查另一行，再次点击以验证状态恢复。要复现，请构建 dui，在专用模拟器中安装示例的调试 APK，设置 `ANDROID_SERIAL`，然后运行 `node scripts/check-compose.mts`。[CI 工作流](../../.github/workflows/android-compose.yml) 包含构建和启动模拟器的命令。
