# Rust 文档（DOM）：设计

[English](../en/rust-dom.md) | 简体中文 | [한국어](../ko/rust-dom.md)

本设计约束 [#2749](https://github.com/de-novo/dui/issues/2749) 的工作：文档 worker 在用 Rust 实现的文档上运行，从而可以删除 jsdom 以及只为它服务的代码。目前发布的 worker 使用 jsdom。Rust 文档是内部开发构建（`DUI_RUST_DOM=1`），默认关闭，不改变任何支持声明。**更改默认值和移除 jsdom 各自需要维护者批准。**

未注明其他来源的数字均来自 2026-12-30 的 `e61158934`。“约”表示估计。

## 1. 谁拥有什么

`crates/dui-dom` 没有 I/O、时钟和随机数。它是文档状态的唯一所有者。页面自己的值（函数、类、promise、模块）仍由 V8 拥有。

| 状态 | `crates/dui-dom/src` 中的所有者 |
|---|---|
| 节点、属性、树及其版本 | `tree.rs`, `nodes.rs`, `attributes.rs`, `markup.rs`, `lists.rs`, `walker.rs` |
| 事件、监听器、中止信号 | `events.rs`, `abort.rs` |
| 样式表、规则、计算值、媒体应答 | `sheet.rs`, `rules.rs`, `style.rs`, `computed.rs`, `selector.rs`, `media.rs` |
| 控件的值、表单、焦点 | `controls.rs`, `focus.rs`，之后是 `forms.rs` |
| 所有观察器的注册、队列和记录 | `observers.rs` |
| 地址、历史、cookie、存储 | `window.rs`, `address.rs`, `cookies.rs`, `storage.rs` |
| 什么还活着 | `free.rs` |

有两样东西不在其中：

- **布局应答。** 几何信息来自 worker 之外的 `dui-layout`。文档按节点编号询问，并保留这次读取。它从不计算尺寸。
- **资源。** 哪些字节应答一个地址以及相应证据，是 [#2930](https://github.com/de-novo/dui/issues/2930) 的规则。文档得到结果：带文本的样式表、带尺寸的图片，或一个错误。

**哪些内容跨越到 Node。** 只有这些形式：数字、UTF-16 文本、文档对象的编号、宿主保存的页面值的位置，以及文本或对象的列表。没有 JSON，也没有树的副本。`wasm.rs` 和 `objects.mts` 是两侧。使用未实现的成员会以其名称结束运行，除非第 6 节决定省略它。

## 2. 替换与删除

worker 自己的文件按模块路径导入 jsdom。开发构建用 `adapters/rust-dom/engine` 中的小入口应答这些路径，`crates/dui-render-browserless/build.rs` 列出每个被替换的文件。这就是替换的全部接口：**worker 的任何文件都不询问自己运行在哪个文档上。** 在切换之前，jsdom 构建逐字节不变。

切换分三个拉取请求进行：

1. 默认构建使用 Rust 文档。jsdom 保留在一个开发构建中，用于比较。
2. 第二次批准之后：删除 jsdom、下列文件、`build.rs` 中的列表，以及只处理 jsdom 内部名称的入口。
3. 剩余文件直接询问文档。

| 删除 | 文件 | 行 |
|---|---:|---:|
| `adapters/browserless-execute/layout`: `intersection-options.mts` | 1 | 995 |
| `popover.mts` 和 `popover/{buttons,invokers,selectors,state}.mts` | 5 | 871 |
| `run/{replay-gesture,navigation}.mts` | 2 | 652 |
| `time/{opacity,instant-host,focus-host}.mts` | 3 | 601 |
| `document/{shadow-trees.mjs,control-handles,mutation-handles,address-reads}` | 4 | 907 |
| `dedicated/{serialization,worker,scope,rejections,messages,events}.mts` | 6 | 1,433 |
| `host/`：表单数据、观察器、range 和 email 输入、沙箱、参数、错误、框架、接口、反射、媒体区间、节点类型、硬件 | 15 | 1,955 |
| `network/{served-resources,bodies,links,blob-urls}.mts`, `network/blob-urls/signals.mts` | 5 | 589 |
| `fonts/font-descriptors.mts`, `dom/{inner-text,blob-streams}.mjs`, `style/style-blocks.mts`, `style/viewport.mjs`, `style/window-facts/*`（五个文件） | 10 | 841 |
| **worker 文件** | **51** | 28,698 中的 **8,844** |
| `adapters/rust-dom`: `replaced.mts`, `engine/{utils,interfaces,hooks,implementation,environment,reactions}.mts` | 7 | 344 |

- `network/served-resources.mts` 先在 #2930 下移到 Rust。之后它从本列表中去掉。
- **保留的部分：** 约 19,850 行。在 `a43a4d2ee` 时为 16,268 行宿主代码和 3,602 行逻辑。宿主代码中最多 5,793 行读取或更改元素，文档进入 Rust 后可以跟进。6,075 行是页面调用的类和回调，2,937 行使用 Node、`vm` 或 V8 的内存，1,463 行只把值传给 Rust 规则（[列表](https://github.com/de-novo/dui/issues/2930#issuecomment-8204841069)）。
- **#2930 负责** 整个 `XMLHttpRequest`（546 行）和 `fetch`，以及两个文档都调用的约 475 行逻辑。对定时器和时钟，它没有发现收益。因此 19,850 行中的大部分在切换后保留，后续需要逐部分决定。
- npm 包 jsdom 连同只有它需要的一切一起删除。打包后的 worker 带 jsdom 为 9.0 MB，不带为 7.2 MB。
- `adapters/browserless-execute/rules` 中只被已删除文件调用的 Rust 规则也删除，除非 `dui-dom` 调用它。

## 3. 对象的生命周期

- 文档的对象有编号。**编号从不重复使用。** 请求已结束的对象会停止运行，绝不会返回另一个对象。
- 页面仍持有什么由 V8 决定。文档仍需要什么由 `free.rs` 决定：树、焦点、等待中的任务、记录、监听器。在有人决定新字段保留什么之前，它无法通过编译。
- 只在接近上限的内存检查点，或文档使用超过 8 MiB 且达到上次回收后的一倍半时才回收（[#3094](https://github.com/de-novo/dui/pull/3094)）。第二种只取决于页面，从不取决于时间，因此两次运行在相同时刻回收。
- **能看到自己垃圾的页面** 会创建 `WeakRef` 或 `FinalizationRegistry`。这时只进行第二种回收，因为页面在每次运行中都在相同时刻看到它（[#3094](https://github.com/de-novo/dui/pull/3094)）。
- **中止信号。** 目前在两个文档上，带信号的 `Request` 也算作这类页面，因为回收可能丢失它的中止。在 Rust 文档上，信号是我们自己的对象，Rust 中的 `fetch`（#2930）可以把请求到信号的链接保存在 `dui-dom` 中。这样页面看不到回收，这些页面的标志也随之消失。这是切换的条件，因为这里读取的全部九个应用的构建中都有 `AbortController`。`WeakRef` 在其中四个里，它们的界面是否会用到还需要统计。

## 4. 与 #2930 的规则合为一个模块

已与 #2930 的负责人达成一致：

1. **每个 worker 一个 WebAssembly 模块、一个实例、一块内存。** 目前有三个：规则、`XMLHttpRequest` 与 `fetch`，以及本文档。模块内部由 Rust 调用 Rust，中间没有 JavaScript。
2. **两种绑定方式，各有用途。** 文档的成员是普通函数，它找到对象的编号并调用原始导出：调用多，值小。wasm-bindgen 用于调用少且涉及页面值的情况：promise、回调、请求。经过 wasm-bindgen 的一个属性约需 3,500 条指令，带查找的空原始导出需要 155 条。
3. **2026-12-30 已将 `dui-dom` 和页面对象放入一个模块试验。** 七个已构建页面除 metrics 和 memory 字段外，报告与两个模块时相同，其中两个通过它发出请求。模块为 2.90 MB，而不是 3.42 MB。空页面的指令减少 2.7%，七个页面的中位数减少 2.3%，最差的增加 4.1%。其配置为不带 LTO 的 `opt-level = 3`：使用目前的体积配置时，两个应用多花 9.8%。陷阱会同时结束两部分，运行以其原因结束（[#3073](https://github.com/de-novo/dui/pull/3073)）。没有试验过写报告期间的陷阱。**未证明：** 单模块上的页面测试，以及收益中有多少来自 `panic = "abort"`。
4. **由文档启动模块，** 因为它创建 window。页面对象需要 window，所以它们的导入在其后附加。每个 worker 有一个文档实例：页面创建的文档也在其中，框架没有。
5. jsdom 构建通过 Cargo feature 链接不含 `dui-dom` 的模块。
6. 模块中的每一方都遵守三条规则：页面代码运行时不借用我们的状态，panic 或陷阱结束运行，所有部分共用一个 1 MiB 的栈。

**观察器。** 顺序、阈值和队列的规则已经在 Rust 中（`rules/observers*`, `rules/resize*`, `rules/intersection*`）。它们改为对传入状态进行操作的函数。状态、编号和类在 `dui-dom` 中。#2930 不移植其中任何内容。

**顺序：** 模块的宿主值通过安装调用传入；与 `dui-dom` 在一个模块中使用两种绑定方式；用一个 crate 链接两者；其他规则最后。

**不重复移植：** #2930 负责两个文档都调用的逻辑：提供的资源、样式表文本、模块解析、来源、图片、脚本顺序。本设计负责第 2 节表中的全部内容。

## 5. 按需要划分的部分

当某个界面或具名模式用到某个部分时才构建它。它的第一个拉取请求写明该界面。大小是不含测试的 Rust 行数。

比较在两个文档上运行十个固定版本应用的已构建页面，共 89 个界面。两个 Next.js 应用从本地服务器运行，其他从文件运行。“脚本已运行”表示页面脚本在两边都运行了。

| 2026-12-30，main `90d2f24b6` 加三条线的所有未合并分支 | 界面 |
|---|---:|
| 全部 | 89 |
| 停止 | 0 |
| 两个文档上都没有自己的内容：没有服务器的 memos | 4 |
| 两边都运行了脚本，且页面显示自己的内容 | 85 |
| 其中相同 | 51 |
| 其中不同，全部列在下面 | 34 |

**这 34 处差异是什么。** 除一处外都在文本或 `<noscript>` 的内容中，另一处是计时器的数量。没有缺少元素。这些界面中有 31 个 Rust 文档正确，3 个有误。

| 差异：先是 jsdom，后是 Rust 文档 | 界面 | 谁正确 |
|---|---:|---|
| Next.js 的实时区域中，先是 `clip: rect(0px 0px 0px 0px)`，后是带逗号的写法。shadcn-store 的聊天界面还有 jsdom 编造的 `min-size`，以及被 jsdom 合并为 `border: 0px` 的 `border: none; border-width: 0px`；最后这种写法尚未在 Chrome 中测量 | 22 | 我们正确。Chrome 159 写逗号 |
| 同样的 `clip` 和字体名引号，以及先是 `margin: 0px 0px 20px`，后是多出第四个值 `0px`，出现在两个应用的 `/_global-error` | 2 | **`margin` 是 jsdom 正确。** 最短的写法才对。在 B 线修复 |
| `<noscript>` 先读作元素，后读作文本 | 5 | 按 [HTML 标准](https://html.spec.whatwg.org/multipage/scripting.html#the-noscript-element)，我们正确：在运行脚本的地方它是文本 |
| frigate `/login` 上 `pendingTimers` 先是 0，后是 1。画面相同 | 1 | **jsdom 正确。** 检查焦点的帧多了一个。在 B 线修复 |
| 字体名先无引号，后为带引号的 `"Segoe UI"`。两个界面也有下一行的差异 | 2 | 我们正确。Chrome 159 保留含空格名称的引号 |
| 仅先是 `outline: medium`，后是 `outline: none` | 2 | 我们正确。Chrome 159 保留脚本写入的 `none` |

仅在 main 上，有 29 个界面运行了脚本，59 个停止。之所以统计“自己的内容”，是因为根元素为空的页面在任何文档上都相同，什么也证明不了。memos `/explore` 又与能应答的服务器一起运行了一次：397 个元素，其中两个是带影子树的 `<relative-time>`，没有差异。

**每个应用一次点击**，且必须改变页面。比较点击后的控件和标记。

| 应用 | 点击 | 之后的控件 | 文本 |
|---|---|---|---|
| astro-paper | 主题切换 | 相同 | 相同 |
| astrowind | 页头中的菜单 | 相同 | 相同 |
| large-router | 指向另一路由的链接 | 相同 | 相同 |
| angular-realworld | 指向另一路由的链接 | 相同 | 除 `<noscript>` 外相同 |
| frigate | “Add Camera Group”按钮，打开对话框 | 相同，21 个 | `outline: medium` |
| shadcn-admin | 侧栏中的按钮 | 相同 | `outline: medium` |
| next-shadcn-admin | 第一个界面上的按钮 | 相同 | 带逗号的 `clip` |
| shadcn-vue-admin | 菜单按钮，打开菜单 | 相同 | `outline: medium`，字体名的引号 |
| shadcn-store | 菜单按钮，打开菜单 | 相同 | 带逗号的 `clip` |
| memos | 尚未选定。它需要服务器 | | |

**Next.js 算作已覆盖的条件** 是脚本在两个文档上都运行，且一次点击改变了页面。前一半对全部 24 个界面成立，后一半对两个应用都成立。本文的较早版本在脚本没有运行的情况下把它们算作相同：从文件运行时，worker 拒绝带 `async` 脚本的页面。

| # | 部分 | 谁需要 | 验收 | 大小，约 | 需要 |
|---|---|---|---|---:|---|
| 1 | 自定义元素：`define`、`get`、已解析和已创建元素的升级、`connectedCallback`、`disconnectedCallback`、带 `observedAttributes` 的 `attributeChangedCallback` | astrowind：页头、主题切换和统计都是这类元素，15 个界面中 14 个停止。memos：`<relative-time>`，4 个全部停止。astro-paper 也有最后一个回调 | 这些界面相同；`html_reflection.rs` 和 `dom_node_identity.rs` 的自定义元素用例 | 450 | 无 |
| 2 | 带 `::view-transition-*` 的选择器：在静止页面上不匹配任何元素。库读取的 `mask` 及其他简写的计算值。元素的 `scrollTop` 和 `scrollLeft` | astro-paper，全部 15 个界面。shadcn-store，4 个。shadcn-vue-admin，仪表板上的图表。两个 Next.js 应用的聊天 | 这些界面相同 | 150 | 无 |
| 3 | 影子树：`attachShadow`、插槽、内部样式、跨边界事件 | Next.js 的路由播报器：24 个界面中 18 个，即每个运行脚本的页面。memos `<relative-time>` | 这些界面相同；10 个测试 | 600 | 有自己类的元素需要 1 |
| 4 | `email` 和 `range` 的值与有效性，提交前的原生验证 | `email`：astrowind、memos、angular-realworld 和另外四个。`range`：memos 音频、frigate | 输入后的登录表单相同；`email_input.rs` 和 `range_input.rs` 的主 window 用例 | 350 | 无 |
| 5 | `new FormData(form, submitter)`、其列表和 `formdata` 事件 | React 和 Next.js 的表单操作，其等待状态可见。Shoelace 在该事件中加入字段的值 | 该模式的一个页面 | 200 | 4 |
| 6 | 弹出层：`popovertarget`、显示与隐藏、`:popover-open`、`toggle` | astro-paper，文章的目录 | 对它的点击相同；它用到的 `popover.rs` 用例 | 300 | 无 |
| 7 | `<iframe>` 作为有盒子而无文档的元素。按名称拒绝其 window | memos `/explore`，嵌入视频的备忘录。dui 不加载外部页面 | 该屏幕相同 | 60 | 无 |
| 8 | `dui-dom` 中的观察器状态 | frigate 的实时页面（`ResizeObserver`）、astrowind（`IntersectionObserver`）、frigate 设置（`MutationObserver`） | 这些界面在移动后的代码上相同 | 500 | 第 4 节 |
| 9 | 脚本创建的样式表：`new CSSStyleSheet`、`replaceSync`、文档和影子树的 `adoptedStyleSheets` | Vuetify 和下面的包。十个应用的静止界面中没有 | 一个用 Vuetify 制作的页面相同 | 150 | 影子树需要 3 |

**第 3 部分的第一版省略什么。** jsdom 两者都有。在实现之前，它们以名称结束运行。

| 省略 | 谁需要 |
|---|---|
| 针对插槽中元素的 `::slotted()` | 第 6 节 75 个包中的 6 个：Shoelace、Web Awesome、Ionic、Ionicons、Swiper、Framework7。十个应用中没有 |
| 第 9 部分 | 同样的六个，在其影子树中。在文档中：用于主题的 Vuetify、PrimeNG、React Aria，以及两个 Next.js 应用都附带的 react-resizable-panels |

两者都在 web 语料库中重新统计。

### 离开计数的测试

636 个页面测试中 392 个通过，244 个失败。各组按每个测试的源码所用内容统计，因此接近但不精确。**这是给维护者移除表的提案。** 在 jsdom 移除之前，测试为 jsdom 保留。移除测试的拉取请求逐个列出名称。在该决定之前不移除任何测试。

| 组 | 失败 | 十个应用的界面需要吗？ | 提案 |
|---|---:|---|---|
| Worker | 78 | 静止时没有一个启动它 | 不构建。全部离开计数 |
| 框架的 window | 54 | 没有一个读取框架的 window | 不构建。26 个只测试框架，离开。另外 28 个在每个 window 中测试别的内容：保留主 window，去掉框架 |
| Blob、`File` 和对象 URL | 25 | 用于下载和用户选择的文件。没有选定状态用到 | 不构建。全部离开 |
| `FormData` | 14 | 第 5 部分 | 保留，除非测试只读取框架或 worker |
| 电子邮件、范围、月份 | 15 | 第 4 部分。月份：不需要 | 月份的 7 个随第 6 节中的对应行离开 |
| 弹出层 | 12 | 第 6 部分 | 保留。嵌套弹出层的顺序最后构建 |
| 影子树和插槽 | 15 | 第 3 部分 | 保留 |
| 字体 | 5 | 没有静止页面调用 `FontFace` | 随第 6 节中的对应行决定 |
| 其他 | 26 | 逐个阅读：更新客户端、登录、滚动、文本 | 保留 |

**用户会失去什么** 见第 6 节。

### 时间

2026-12-30 18:00 KST 的估计。“工作”是智能体的工作时间，“轮次”是每轮 10 到 20 分钟的检查。

| 线 | 剩余 | 工作 | 轮次 |
|---|---|---|---:|
| A | 1、3 和 6 已作为 [#3054](https://github.com/de-novo/dui/pull/3054)、[#3060](https://github.com/de-novo/dui/pull/3060) 和 [#3072](https://github.com/de-novo/dui/pull/3072) 打开。然后是 7 | 1 到 3 小时 | 4 |
| B | 2、4、5 和 9 已作为 [#3053](https://github.com/de-novo/dui/pull/3053)、[#3055](https://github.com/de-novo/dui/pull/3055)、[#3056](https://github.com/de-novo/dui/pull/3056)、[#3071](https://github.com/de-novo/dui/pull/3071)、[#3079](https://github.com/de-novo/dui/pull/3079)、[#3087](https://github.com/de-novo/dui/pull/3087) 和 [#3098](https://github.com/de-novo/dui/pull/3098) 打开。然后是比较接下来显示的内容 | 2 到 4 小时 | 4 |
| C | 省略项、更改的成本、保持打开的页面的内存、点击、第 8 部分、单模块 | 8 到 14 小时 | 9 |

**最早可在 2027-01-02 提议切换。** C 线最长，由它决定日期。有两件事可能使日期推移数天，目前都无法估计：第 8 节的框架和 web 语料库还会显示什么，以及对第 6 节的决定。

## 6. 已决定的省略

**我们决定不构建的成员不会结束运行。** 页面继续运行，该成员以两种方式之一表现，卡片的报告写明它的名称。

- **不存在**，如同没有它的浏览器。`"name" in object` 为 false，因此检测它的页面会走另一条路。
- **标准规定的错误**，用于缺少该成员会出错但已准备好应对失败的页面。例如：脚本无法加载的 `Worker` 触发 `error`。

只有未知的缺口才停止运行。已决定的省略是 `crates/dui-dom` 中一个列表里的一行。列表中的名称进入报告已有的缺失浏览器 API 字段。

**不会因已决定的省略而失去 jsdom 显示的任何界面。** 遇到真实页面的行会成为第 5 节的一个部分，并离开本表。

**页面多久遇到一行。** 2026-12-30 的三次查找：

- *调用。* 十个应用中八个应用的 65 个界面，在 jsdom 上运行脚本，并为每个成员加上计数器。**没有一个被调用。** 这是静止的页面：点击可能触发调用。第 8 节的点击会回答这一点。
- *构建。* 十个应用附带的脚本。
- *包。* [#2931](https://github.com/de-novo/dui/issues/2931) 列表中附带脚本的 75 个包的最新版本：React、Vue、Svelte 和 Angular 的组件库、文档主题、图表、公式和动画。那里是按样式选择的，因此地图、编辑器和视频库很少。十个应用自己的包补足了一部分：其中有 maplibre-gl、monaco-editor 和 hls.js。

| 成员 | jsdom 目前绘制而将会消失的内容 | 谁在使用 | 代替它的内容 |
|---|---|---|---|
| `src` 是同一应用的屏幕，或在 HTML 文件中直接写有 `srcdoc` 的 `<iframe>` 的 window | 无。dui 单独运行该应用屏幕，并把它绘制在框架中（[源模型](../en/source-model.md#embedded-documents)）。这必须保持，且不需要框架的 window：`frame_documents.rs` 的三个测试在两种文档上都通过。`srcdoc` 只在页面尚未运行时绘制。运行之后，两种文档上都是空盒子 | 没有应用写 `srcdoc`。在包中它只是属性列表里的名称 | 相同的画面，随第 7 部分 |
| 读取框架文档的脚本 | 从框架复制到页面的文本。周围页面保留 | 视频和幻灯片库，将图表保存为图片。React 和焦点辅助工具只在焦点位于框架内时询问 | `contentDocument` 和 `contentWindow` 都为 null，如同不在文档中的框架 |
| `new Worker` | **只有 worker 计算的内容。** 周围页面保留 | frigate（配置编辑器，7 个文件）、memos（2）、astro-paper（搜索，1）。包中有 mathjax（语音）和 quasar | `error` 事件。它们各自是否会走另一条路尚未检查 |
| 由 `Blob` 创建的 worker | 同上 | maplibre-gl 和 hls.js，两者都在点击之后或有网络应答时。地图还需要 dui 没有的 WebGL，因此目前也不绘制地图 | 同上 |
| 来自 `blob:` 地址的图片 | 无。报告写明 `blob URL unavailable for images` | 15 个带 `createObjectURL` 的包中的 8 个：用户所选文件的预览。5 个用于下载，一个用于 worker，一个用于字幕 | 图片的 `error` 事件 |
| 从 `blob:` 地址读取的数据 | **页面自己生成并读回的文本。** 周围页面保留 | plyr，网络应答之后的视频字幕。没有应用 | `fetch` 以 `TypeError` 拒绝，如同网络错误 |
| 脚本中的 `FontFace` | **使用该字体的文本** | maplibre-gl、memos（其编辑器） | 不存在。`document.fonts.ready` 可用 |
| 月份字段的 `valueAsNumber` 和步进 | **由月份计算出的文本** | 没有应用或包读取它 | 未决定。它不能不存在，因为其他字段共用该成员，而 `NaN` 会是编造的值。它以名称结束运行。正确的值约需十行 |
| `createRange`、`indexedDB`、视频的 `buffered` | 尚未统计 | 没有静止界面调用 `createRange` | 未决定。它们以名称结束运行 |

**这些行由维护者决定。** 在决定之前，没有任何一条线构建或移除它们。只有 worker 行和来自 `blob:` 地址的数据会失去 jsdom 绘制的内容：那时该内容缺失，只有报告说明这一点。在 397 条路由中，Excalidraw `/` 使用了 FontFace 并读取了 indexedDB。Solid CodeImage `/` 和 `/404` 也读取了 indexedDB。这三条路由在存储为空和缺少该 API 时的初始正文相同。在 Solid CodeImage `/` 隐藏 createRange 后，编辑器光标元素消失了。

`formdata` 事件于 2026-12-30 离开本表：Shoelace 用到它，因此它在第 5 部分。

## 7. 限制

在一台安静的机器上测量，只测第一个界面，两个文档轮流进行，用于决定时至少 9 轮。每个应用都必须满足，而不是平均值。

| | 限制 | 首批数字，3 轮 |
|---|---|---|
| 一个界面的实际时间和处理器时间 | 不高于 jsdom | 在两边都运行了脚本的四个应用中，0.47 到 0.74 秒对 0.76 到 1.11 秒，少 33 到 38%，处理器时间少 27 到 32% |
| 进程的峰值内存 | 不高于 jsdom | 同样四个应用中，148 到 203 MB 对 154 到 204 MB |
| 空页面 | 不高于 jsdom | 未在这台机器上测量 |
| 对一个文本更改 60,000 次（[#2911](https://github.com/de-novo/dui/pull/2911)） | 低于上限，峰值不高于 jsdom | 453 对 516 MB |
| 读取成员 | 1 µs | 0.4 到 0.8 µs，`querySelector` 1.0。jsdom：0.1 和 0.7 |
| 更改属性或创建元素 | 不高于 jsdom | **未满足：** 使用 [#3070](https://github.com/de-novo/dui/pull/3070) 为 8.7 和 21.7 µs，之前为 19.7 和 24.8，jsdom 为 6.5 和 16.4。在繁忙的机器上循环 200,000 次。这是 C 线的工作 |

**2026-12-30 的性能剖析。** 第 1 节的数字、文本和对象形式保持不变：更改的大部分时间花在 worker 自身观察器的记录上，而页面看不到这些记录。将它们保留在 Rust 中后，更改属性降至 8.7 µs。此后创建元素的最大成本，在两个文档上都是为获取源码位置而读取栈。[#3057](https://github.com/de-novo/dui/pull/3057) 在两边都降低了它，因此限制以更快的 jsdom 为准。

**保持打开的页面。** 2026-12-30 测量：一个页面，每次保存替换约 600 个节点，使用 dui 发布的 384 MiB 内存限制。“计量值”是 worker 计入该限制的数量。

| 250 次保存 | 结束时的进程 | 计量值 |
|---|---:|---:|
| main 上的 jsdom | 344 MB | 起初 41 MiB，之后最高 200，从不低于 101 |
| 带 [#3089](https://github.com/de-novo/dui/pull/3089) 的 jsdom | 187 MB | 42 到 43 MiB |
| 带 #3089 的 Rust DOM | 380 MB | 最低时 50 到 57 MiB，两次回收之间最高 141 |
| 带 #3089 和 [#3094](https://github.com/de-novo/dui/pull/3094) 的 Rust DOM | 235 MB | 最低时 46 到 52 MiB，最高 64 |

**在保持打开的页面上，仍未满足“不高于 jsdom”的限制。** 差距约 50 MB：从不缩小的 WebAssembly 内存占 18，V8 的堆占 26，其余占 10。这是 C 线的 [#3093](https://github.com/de-novo/dui/issues/3093)。

**带 `WeakRef` 的同一页面，500 次保存。** 起初文档对这类页面什么都不释放，我们自己的句柄表保留了每个被替换的列表。

| | 在一个打开页面上的保存 | 计量值 | 结束时的进程 |
|---|---:|---:|---:|
| 带 #3089 的 jsdom | 500 | 42 到 43 MiB | 187 MB |
| 带 #3089 的 Rust DOM | 158，然后重新打开页面 | 最高 302 MiB | 471 MB |
| 带 #3089 和 [#3094](https://github.com/de-novo/dui/pull/3094) 的 Rust DOM | 500 | 46 到 73 MiB | 246 MB |

一个 500 次保存的页面测试守住这一点。因其他原因达到上限的页面也不会失败：它以 `{"follow":"reload","because":"memory"}` 结束，被重新打开并说明这一点。此时只存在于打开页面中的状态会丢失。

## 8. 何时提议切换

以下全部满足，并在 #2749 中附上链接：

1. 十个应用的每个界面，以及每个应用中一次改变页面的点击，在两个文档上相同，或差异已证明是 jsdom 的错误。报告写明已比较的界面数和全部界面数。
2. 每个受支持框架的一个页面同样如此：React、Next.js、Vue、Svelte、Angular、Astro。web 语料库也是如此。每次停止都以缺少内容的名称列出。报告统计三组：带脚本比较、不带脚本比较、停止。

   Web 语料库以[展示列表](../../scripts/showcase-projects.json)中的 15 个条目和 [large-router](../../fixtures/large-router) 为起点。统计构建生成的 HTML 页面、固定的起始路由以及 `dui map` 找到的具体路由。同一构建中的每条路由只计一次，包括 CoreUI 的两个条目以及与十个应用重叠的路由。构建失败的项目和没有具体地址的路由模板另列。计入十个应用中的具体路径，large-router 的两个参数使用 `one`。相同的 Next.js 错误文档只计一次。两个 Next.js 项目的映射都超时了，因此构建出的 HTML 可能遗漏客户端路由。在 `51fb5c02a` 上，比较覆盖了 397 条不同的路由。仓库跟踪的 73 个含脚本的 HTML 文件中，65 个是单独统计的测试样例。其余 8 个包括上面已统计的 large-router 入口和来自站点、实验及证据的 7 个文件。只有两个文档都执行了脚本才算带脚本比较。静态树一致本身无法证明脚本运行过。

3. 除维护者移出计数的测试外，所有页面测试通过。
4. 满足第 7 节的限制。
5. 已统计能看到自己垃圾的页面。每个都保持在上限之下，或如第 7 节所述重新打开。
6. 没有因已决定的省略而失去 jsdom 显示的界面。
7. worker 的内存、处理器和时间限制在 Rust 文档上有通过的测试。
8. 实时视图、保存和重放在真实查看器中基于 Rust 文档运行。

然后由维护者决定切换，之后再决定移除 jsdom。

## 9. 工作线

三条线各有自己的文件。`members.rs` 和 `names.txt` 中的表是共用的：每条线只为自己的部分添加行，并在推送前合并 main。

| 线 | 部分 | 文件 |
|---|---|---|
| A，元素 | 1、3、6、7 | `tree.rs`, `nodes.rs`, `markup.rs`, `lists.rs`, `events.rs`，新文件 `custom.rs`, `shadow.rs`, `popover.rs` |
| B，样式和表单 | 2、4、5、9 | `selector.rs`, `sheet.rs`, `rules.rs`, `style.rs`, `computed.rs`, `media.rs`, `controls.rs`, `focus.rs`，新文件 `forms.rs` |
| C，边界和生命周期 | 8、第 4 节、限制、中止信号、比较 | `wasm.rs`, `value.rs`, `free.rs`, `observers.rs`, `abort.rs`, `window.rs`, `adapters/rust-dom`, `build.rs` |

A 排在最前，因为它打开的界面最多。如果只有两条线，B 的第 2 部分归 A，B 的其余部分归 C。每个拉取请求说明它打开哪些界面、页面测试的数量如何变化，以及它在 `adapters/rust-dom` 中增加和删除多少行。
