# 模块边界与版本

[English](../en/modules.md) | 简体中文 | [한국어](../ko/modules.md)

每行定义一项职责，同一 crate 可承担多项职责。遵守[依赖规则](architecture.md#engine-boundaries)，保留 `dui-ports` 中的三个接口（`TypeOracle`、`Host`、`Renderer`）。仅在存在独立使用方或依赖边界时拆分 crate。

| 模块 | 实现位置 | 职责与测试 |
|---|---|---|
| 核心模型 | `dui-core`, `dui-expand` | 校验事实并确定性展开模型。拒绝无效引用。 |
| 源码分析 | `dui-lang-html`, `dui-lang-typescript` | 提取候选项和位置。测试缺少类型的情况，区分候选与观察结果。 对于 TypeScript，Rust 将前 2048 个有效查询按文件分组并还原调用方的元数据。它规划快照更新，转换 UTF-8 与 UTF-16 偏移，合并覆盖解析错误的纯类型区间，并选择模块解析结果和 JSX 来源。Rust 将检查器的结果转换为有界的值结构，跟踪常量别名，核对 JSON 证据，并记录存储和 fetch 事实。只有项目的官方编译器判定类型。Node 宿主持有活动快照和编译器对象，在单次请求中提供句柄，并提供 ECMAScript Unicode 属性、区域排序和进程采样。Rust 汇总内存并为整个请求执行统一的超时限制。`dui scan` 的事实也由 Rust 读取。其宿主 `adapters/typescript/compiler-host.mts` 只持有活动编译器，并按句柄回答调用。运行 `npm ci` 后执行 `cargo test --locked -p dui-lang-typescript --lib semantic_oracle` 和 `cargo test --locked -p dui-lang-typescript --test compiler_parse_resolve --test route_outlets`。 [#2271](https://github.com/de-novo/dui/issues/2271) |
| 执行环境 | `dui-render-browserless`, `adapters/browserless-execute` | 管理运行中的 DOM、事件和队列。测试执行限制、失败和取消。 导入被拒绝后，检查同一模块的新版本能否恢复最新结果。保留其他脚本的错误。Rust 检查响应类型并跟踪尚未解决的导入。宿主将每个异常与对应的代次关联。 在 Unix 上，Rust CLI 为每个工作进程管理独立的进程组。检查强制终止 CLI 后，正在执行的构建产物服务端入口和启动期间服务器停止的页面是否都在 2 秒内退出。 当 `TMPDIR` 包含符号链接时，服务端工作进程的 `HOME` 必须使用与获准写入的专用目录相同的物理路径。 Rust 按到期时间和注册顺序处理服务端计时器，在宿主工作期间暂停虚拟时间，并限制重复回调次数。Node 保留实际回调、异步上下文和编解码器钩子。运行 `cargo test --locked -p dui-render-browserless --lib server` 检查规则和构建后的入口。 两个工作进程都向宿主交还三次控制权。Rust 在出现内存压力后持续请求回收，最后一轮始终回收。只有最终的堆与外部内存总量超过上限才判定失败。 两份报告都保留首次达到峰值的样本。当更新用掉打开文档时剩余空间的 50% 时，文档工作进程在连续 2 秒没有新输入后重启。达到 75% 时立即重启。 Rust 生成四对压缩和解压缩绑定。宿主跟踪尚未完成的写入和刷新操作，让两次读取之间的计时器仍可运行。 服务器、文档和可选的参考捕获使用相同的 Rust 规则确定初始时间和种子生成的值。各宿主独立维护读取位置并安装原生绑定。 Rust 为两种服务器接口写出最终的方法、标头、Cookie、查询参数替换值、来源和已记录的路由匹配器。Node 应用构建产物中的正则表达式，并绑定 URL、请求、响应和流。 Rust 准备服务器构造约定并对已声明的服务器资源进行分类。即使绝对 URL 明确没有响应，它仍优先于路径的响应。Rust 判断路径、打开标志和资源名称是否位于受限根目录内。Rust 解码源码映射，判断文件是否由开发者编写，并标注每个元素的来源。Node 读取文件，宿主保留实时元素。Node 解析链接、加载实际导出值并绑定宿主输入输出。 Rust 选择已声明的资源响应，检查请求和 GraphQL 证据并限制内联加载量。运行中的页面可请求本地构建资源和限定范围内的更新。没有响应的 fetch 不会建立外部连接。Node 绑定实际响应、信号和页面事件。 |
| 状态机 | `dui-core::state_machine`, `dui-app::explorer` | 核心构建转换，应用层协调探索。重放相同画面下出现分歧的历史。 |
| 样式引擎 | `dui-built-css`, `dui-css`, `dui-remote-cache` | 解析编译后的声明。测试层叠结果和未解析值。 |
| 布局引擎 | `dui-layout`, `dui-layout-reads` | 计算几何和文本位置。将测量值与全新运行结果对比。 |
| 渲染器 | `adapters/render-gpui` | 按模型坐标绘制，不重新布局。比较像素并记录不支持的绘制操作。 |
| 平台适配器 | `dui-native-map`, `dui-loopback`, `adapters/native-map` | 转换原生输入或获取本地响应。检查来源与主机限制。 |
| 浏览器连接 | `dui-chromium` | 为显式启用的捕获和开发检查查找、启动并控制 Chromium。测试连接中断、不完整的应答和被拒绝的命令。 |
| 查看器 | `apps/desktop`, `adapters/render-gpui/src/viewer`, `crates/dui/src/viewer` | 管理选择和版本。在桌面和 WebAssembly 中分别验证最新画面。 |
| 存储 | `dui-storage` | 持久化运行结果与缓存。测试升级和重新打开旧记录。 |
| CLI / MCP | `dui`, `dui-app` | CLI 连接适配器，应用层协调用例。检查命令和工具输出。 |
| 验证 | `tools/check`, `tools/live-check` | 对照独立证据。测试能否发现刻意引入的差异和过期结果。 |

运行实测外观生成器前，先安装 Rust 的 `wasm32-unknown-unknown` 目标并运行 `npm run build:native-map`。Rust 示例 `look-tools` 读取 Apple 探针数据、检查颜色令牌并推断色调。它根据已记录的测量值生成 UIKit 分页圆点、分页指示器、刷新指示器、滚动条和文本光标。它还生成 UIKit 分段控件、AppKit 方框、行选择区域、图片边框、文本区域、状态项、滑块、进度条和进度环，并在两个表中展开非活动状态的颜色和动画条件。Rust 还负责确定 UIKit 面板的生成顺序、选择不透明的系统颜色，并生成提醒框、操作表、菜单、弹出框、词典和字体面板、粘贴按钮、共享表单、文件选择器和文稿启动画面。Rust 还生成其余的底部表单、颜色选择器和文本格式项，再根据测量值应用分栏视图、导航背景以及手机和平板电脑的标签页样式。Rust 还根据尺寸选择 Apple 控件的样式覆盖项，组装实测字形图层，计算 AppKit 阴影分布和按钮状态，验证颜色，并生成 UIKit 行和步进器的样式。其 TypeScript 绑定以 JSON 形式将表和测量值传给 Rust。示例 [`apple-looks`](../../crates/dui-native-map/examples/apple-looks.rs) 用 Rust 生成完整的 UIKit 表和 AppKit 表，包括合并 iPhone 与 Mac Catalyst 的案例、行高以及色调的深浅。在 Mac 上，它还会用其他色调绘制宿主的案例，并记录发生变化的颜色。它不需要 Node，也不需要 Wasm 构建。运行 `cargo run -p dui-native-map --example apple-looks -- uikit` 可将生成的表与已记录的表进行比较，不会写入文件。[`gtk-looks`](../../crates/dui-native-map/examples/gtk-looks.rs) 示例以同样的方式生成 `adwaita` 和 `gtk` 表，并记录 GTK 宿主的测量结果：控件信息、从图片读取的数值和动画曲线。

Rust 根据记录的测量值生成 AppKit 列浏览器、标尺和滑动选择器。运行 `cargo run -p dui-native-map --example apple-looks -- appkit` 可比较完整的表格，无需写入文件。

Rust AppKit 生成器根据测量边界计算展开标记、路径箭头和规则编辑器按钮。测试将 13 个字形与已记录的 AppKit 表进行比较。

Rust 示例 `android-looks` 根据已记录的测量值生成 Android 框架控件以及 Material Components 的两种设计，即 Material 3 及其之前的设计，还生成 Jetpack Compose 的外观。运行 `cargo run -p dui-native-map --example android-looks --` 并指定 `android-views`、`android-material`、`android-material2` 或 `compose`，可在不写入文件的情况下将相应的表与已记录的表进行比较。示例 `native-map-tools` 的测试会用工具包的记录测量值核对每个平台转换器。测试通过一个 Node 进程（`adapters/native-map/widget-proofs.mts`）调用该示例的 Wasm 构建。先运行 `npm run build:native-map` 构建，再运行 `cargo test -p dui-native-map --example native-map-tools`。

运行 `cargo run --locked -p dui-check -- borrowed-controls` 列出从父级外观继承的控件。添加 `--write` 可更新 `scripts/platforms/borrowed-controls.json`。若出现新的未验证控件，工具会拒绝写入。CI 将完整清单与记录文件进行比对。

运行 `cargo test --locked -p dui-check --example apple-proofs` 检查已记录的符号模式以及 AppKit 和 Catalyst 的度量长度。实时比较仍需要 SDK 证据和现有的 Node 模型转换器。

Rust 示例 `gpui-pictures platform` 将 dui 绘制的平台控件与各宿主记录的图片进行比较。它判定文本及其颜色和位置，并用 `--proofs` 写入图片所证明的内容。`--metric-lengths` 重放以其他单位书写的长度。`gpui-pictures sizes MODELS` 检查 AppKit 控件自身占用的尺寸，仅能在 macOS 上运行。原生输入的转换器仍通过 `adapters/native-map/widget-proofs.mts` 在 Node 中运行。Rust 根据测得的组件信息构建树。`adapters/render-gpui/scripts` 中的脚本仍用于 Android 布局检查、已记录的证据、其他平台脚本和 Pages 验证。

Rust 示例 `motion-host` 记录 Apple 自身框架的小型测量值。在安装了 Xcode 的 macOS 上运行 `cargo run --locked -p dui-check --example motion-host -- record NAME --write`，并指定 `copy-delay`、`tile-fade`、`glass-joins`、`continuous-corners`、`swiftui-shapes` 或 `appkit-frames`，即可更新一个 fixture。`appkit-frames` 无需该标志也会写入。`uikit-names` 将内容表与 UIKit 进行比较，不写入任何文件。

如需采集 iOS 面板参考图，请在安装了 Xcode 的 macOS 上启动首选语言为英语的模拟器，将 `DUI_SIMULATOR` 设为其 UDID，然后运行 `cargo run --locked -p dui-check --example ios-panels -- capture`。Swift 宿主显示 UIKit 面板。离线运行 `cargo run --locked -p dui-check --example ios-panels -- measure` 可替换裁剪图并更新 iPhone 和 iPad 表格。缺少浅色或深色图片时保留之前的测量值。表格沿用原有的来源标识。

Rust 根据记录的表单和单选按钮组边框放置标题、控件和卡片行。令牌字段以相同尺寸的纯文本基线为参照测量各样式。

Rust 在生成两个轴向的滚动条前，检查记录的方向、滑块位置和不透明度。步进器保留上下限处各自的分隔线颜色。

Rust 根据记录的四种样式计算列表和分区布局。测试比较分隔线位置、连续选区、侧边栏文字颜色和徽章位置。

Rust 对表头和行使用相同的列测量值。记录比对涵盖分配宽度的列、层级缩进、选区连接和排序箭头。

分栏窗格和标签侧边栏共享测得的玻璃边缘和阴影分布。比对还会检查字体面板单独的阴影。

AppKit 面板检查比对查找与替换行、表单尺寸、字体工具以及严重警告的绘制命令。

菜单测量值决定快捷键列、状态标记、调色板间距和弹出框箭头的位置。箭头偏离中心时返回测量错误。

AppKit 仪表读取记录的刻度尺寸，检查两个方向的阈值，并与另一 Apple 宿主共享附件形状。

Rust 使用共用尺寸测量值生成 AppKit 分段控件、拆分按钮和标签页视图。记录的用例用于比对组合按钮箭头、窗口光照和各方向的页面边距。

AppKit 外观生成器根据记录的案例生成抽屉边框、轻扫操作和建议列表。运行 `cargo run -p dui-native-map --example apple-looks -- appkit` 比较完整表格。

在仓库根目录比对原生渲染器的元素边界。模型使用 `dui layout-boxes`。SwiftUI 比较仅读取文件并报告超过 2 像素的差异。这些诊断无法单独证明像素一致。

```sh
dui layout-boxes MODEL.json --component ID --width 390 --height 844 --color-scheme light --tree-out tree.json --out web.json
cargo run --locked -p dui-check --example platform-bounds -- compare web.json SwiftUI.json --out report.json
```

## 版本决策

产品统一使用一个 `dui` 版本。根工作区和桌面包与 [Cargo.toml](../../Cargo.toml) 保持一致。[GPUI](../../adapters/render-gpui/Cargo.toml) 等独立构建清单、样例和内部工具的版本不代表产品发布。只有出现外部使用方且需要独立发布周期时才考虑独立 SemVer。先记录公开 API、维护方和兼容性测试。

[源码模型](source-model.md) v1 和[探索图](state-machine.md) v1 分开演进。兼容扩展沿用当前格式。破坏兼容性时升级相应格式，保留旧样例并测试旧读取器、迁移或明确拒绝。仅升级产品版本不会改变格式。

使用有序的[数据库迁移](../../crates/dui-storage/src/migrations.rs)和 [MCP 协议日期](../../crates/dui/src/mcp.rs)。单独跟踪工具数据兼容性。在不兼容地修改查看器消息、存档或独立使用的适配器 API 前，记录生产方和读取方版本，补齐版本标识并测试混合版本。内部 Rust 接口同步演进。

## 各模块的证据

在 PR 证据中记录模块、平台、案例、修订、命令、结果、缺口和下一步。以下等级只适用于该范围。任务状态由看板管理，生成的判定保留在矩阵中，发布遵循[发布条件](roadmap.md#release-gate)。

- **Planned** — 案例定义
- **Experimental** — 原型
- **Implemented** — 产品路径和回归测试
- **Verified** — 独立对比
- **Stable** — 跨支持版本和恢复案例重复验证。

使用 Rust 2024 实现。仅在 Rust 之外保留必要的宿主绑定。移除旧实现前比较输出、失败行为、资源限制和性能。运行下列适用检查以及所改 crate 的测试。

对于观测到的 GraphQL 请求，`crates/dui/src/graphql_shape` 扫描项目文件、比较模式并按请求顺序证明响应结构。现有的 `adapters/graphql-shape/proof.mts` 绑定加载随附的 GraphQL 库，用于解析、内省和验证。`dui` 分别以直接子进程运行三个阶段，共享 10 秒 CPU 预算。即使扩展数据深度嵌套，等价的 JSON 键 `__schema` 写法也提供相同的证据。若有效模式的结果不一致，响应仍未得到证明。运行 `cargo test --locked -p dui --test browserless_expand_cli graphql_mocks` 验证。

```sh
npm run check:version
npm run check:deps
npm run support:matrix -- --check
```

状态探针由 `crates/dui-lang-typescript/src/instrument` 写入源代码，位置来自项目的官方编译器。如果源代码与这些位置不再一致，则拒绝处理。Vite 宿主接收处理完成的文本，不做任何解析。`crates/dui/src/host/build.rs` 准备构建和 Nitro 的暂存副本，`crates/dui/src/universal_web` 中的回环服务器提供静态结果。`adapters/vite/host.mts` 将构建及其插件交给项目的 Vite。

```sh
cargo test --locked -p dui-lang-typescript --lib instrument
cargo test --locked -p dui --bin dui -- host:: universal_web::
npm run check:capture
```

Vite 路由发现由 `crates/dui/src/vite_routes` 负责。它选择文件、读取声明并组装捕获清单。绑定 `adapters/vite/discover.mts` 使用项目的 Vite 解析指定文件并列出节点。Vite 7 没有解析器，因此 `crates/dui/src/vite_typescript.rs` 使用项目的官方 TypeScript 解析，并为节点赋予相同的名称。`crates/dui/src/vite_package.rs` 查找已安装的 Vite 并检查其版本。Vue 路由和模型由 `crates/dui/src/vue` 读取：通过 `adapters/vue/model.mts` 调用项目的 Vue 编译器，脚本和表达式则由项目的官方 TypeScript 解析。

```sh
cargo test --locked -p dui --bin dui -- vite_routes::
```

`crates/dui/src/vue` 负责 Vue 路由选择、模板转换和表格证据。项目编译器绑定提供语法树。Node 按已安装的区域设置排列路由名称。`crates/dui/src/route_inventory/navigation` 解析 Svelte 和 Angular 的声明式链接，将动态调用记录为不透明的语法证据。`crates/dui/src/route_inventory` 的其余代码查找路由表并写入模型。`adapters/vite/route-bridge/src/table.rs` 以 WebAssembly 形式在受限工作进程中读取实时路由对象。`adapters/route-inventory` 中保留一个小型 TypeScript 文件：esbuild 是 Node 包，因此由 `bundle.mts` 调用项目已安装的 esbuild。

```sh
npm ci --prefix fixtures/web-frameworks/vue
cargo test --locked -p dui --bin dui -- route_inventory::navigation:: vue::tests:: --include-ignored
cargo test --locked -p dui --test framework_route_inventory
```

Astro 页面模型由 `crates/dui/src/astro_map` 生成。Rust 读取静态构建，将每个路由与其页面源文件对应，仅当恰好一处静态文本改变时才应用该编辑。其他编辑所影响的页面会隐藏，直到下次构建。此过程不运行 Node 进程。

```sh
cargo test --locked -p dui --bin dui -- astro_map
```

<a id="web-worker-evidence"></a>

## 验证 Web 工作线程的决策

运行 `cargo test --locked -p dui-check --example worker-rules` 直接测试 Rust 决策。运行 `cargo test --locked -p dui-render-browserless` 检查打包的工作线程如何应用这些规则。

**用 Rust 编写的浏览器接口。** `XMLHttpRequest` 和 `fetch` 在 [page crate](../../adapters/browserless-execute/page) 中用 Rust 编写，并作为 WebAssembly 在 Node 中运行。页面通过 `Proxy` 或函数调用它们。两者共用请求的信息、状态的响应、已存储的文件和记录。实际的 `Request` 和 `Response` 对象仍属于引擎。对象、错误和响应属于页面的 realm，页面中可能反向引用请求的值保存在 `WeakMap` 中，因此请求可以被回收。该 crate 还负责查找页面地址对应的内容：构建中的文件、状态的响应或已记录的副本。panic 或 trap 会以 `host-code-failed` 结束运行，页面无法捕获。[生成器](../../tools/check/examples/page-objects.rs)写入 `bindings.js` 和 `compiled.json`。运行 `cargo run --locked -p dui-check --example page-objects` 逐字节比较，加 `-- --test` 检查回收和每种失败方式，修改后加 `-- --write`。运行 `cargo test --locked -p dui-render-browserless --test page_network` 检查页面看到的行为。

**在 Rust DOM 上运行的文档工作线程。** `crates/dui-dom` 是 [#2749](https://github.com/de-novo/dui/issues/2749) 中 Rust DOM 的起点，`adapters/rust-dom` 是它的 JavaScript 一侧。发布的工作线程使用 jsdom，不包含这些代码。构建 `dui-render-browserless` 时设置 `DUI_RUST_DOM=1`，页面便在此 DOM 上运行。该构建原样使用 `adapters/browserless-execute` 的文件，只替换操作 jsdom 内部的文件。`crates/dui-render-browserless/build.rs` 中的表列出这些文件及其替代文件。页面若使用尚未实现的 API，会失败并给出该 API 的名称。在该构建中，文档与 page crate 的浏览器接口是同一个 WebAssembly 模块：构建以 `dom` 特性编译 page crate，其结果不提交。构建需要 Rust 的 `wasm32-unknown-unknown` 目标和 `wasm-bindgen` 0.2.130（`cargo install --locked wasm-bindgen-cli --version 0.2.130`），缺少任何一个时会用一行信息说明并停止。

```sh
cargo test --locked -p dui-dom
DUI_RUST_DOM=1 cargo test --locked -p dui-render-browserless --lib rust_dom
cargo run --locked -p dui-check --example rust-dom -- suites target/dom-suites
cargo run --locked -p dui-check --example rust-dom -- check target/dom-suites
cargo run --locked -p dui-check --example rust-dom -- compare fixtures/large-router/dist
```

`suites` 命令在两种 DOM 上运行文档工作线程的测试，并按名称列出缺少的 API。最后一条命令比较已构建应用的首屏在两种 DOM 上的结果，除时间和内存外有任何差异即失败。请先构建应用：`npm ci --prefix fixtures/large-router && npm run build --prefix fixtures/large-router`。

`check` 命令只在 Rust DOM 上运行这些测试。只有恰好是 [`rust-dom-failing.txt`](../../crates/dui-render-browserless/tests/rust-dom-failing.txt) 中的测试失败时才通过。工作流 `rust-dom.yml` 运行此命令。有测试新通过时，在同一拉取请求中手动删除对应行，或使用 `check --write target/dom-suites` 删除。新增行只能手动添加，并在拉取请求中说明原因。故意请求会被拒绝的值的测试写在文件的第二部分，并且必须通过。

**导入映射。** [Rust 规则](../../adapters/browserless-execute/rules/import_maps.rs)合并文档映射，选择作用域和说明符，拒绝越出目标地址的路径，并为每个工作线程保存成功的解析结果。宿主负责 JSON 解析、URL 序列化和脚本事件。重新生成客户端工作线程后运行 `cargo test --locked -p dui-render-browserless --test import_maps`。

**Canvas 记录。** [Canvas 规则](../../adapters/browserless-execute/rules/canvas)验证绘图状态和路径参数，计算仿射变换并选择拒绝帧的原因。工作线程管理运行时对象，执行可观察的 JavaScript 转换并记录命令，不进行栅格化。运行 `cargo test --locked -p dui-render-browserless --test canvas_records`，通过打包后的上下文检查状态和错误顺序。

**HTTP 正文与响应。** [交换规则](../../adapters/browserless-execute/network/exchange/mod.rs)限制并解码请求正文证据，选择页面可见的录制字段，选择默认内容类型，并决定实时更新的重定向和标头。宿主读取实际的正文、标头列表和响应对象，并传入其字节和字符串。运行 `cargo test --locked -p dui-render-browserless --test http_exchange`，通过打包后的工作线程检查正文类型、流、编码、错误和中止。

**存储与页面请求。** [存储规则](../../adapters/browserless-execute/rules/storage.rs)跟踪首次读取、Cookie 边界和键比较。[事件流解析器](../../adapters/browserless-execute/rules/event_stream.rs)保留未完成的行和重连状态。[HTTP 规则](../../adapters/browserless-execute/rules/http.rs)判断请求方法、请求头、响应正文和缓存指令。工作线程保留运行中的对象，派发事件并读取本地响应。使用 Node 和 OpenSSL 运行 `cargo test --locked -p dui-render-browserless --test page_network` 来检查原始文档工作线程和环回测试用例。这些检查无法证明与强制垃圾回收时的打包工作线程等效。

**由种子生成的密钥。** [密钥规则](../../adapters/browserless-execute/key-rules/lib.rs)决定替换应用的哪些密钥、签名和加密消息，并根据种子计算它们。规则需要 OpenSSL 的素性检验、摘要或曲线上的点时会暂停。宿主给出答案、执行 RSA 幂运算并保存活动的密钥对象。运行 `cargo test --locked -p dui-render-browserless --test document_worker seeded_keys`，将字节与记录的摘要进行比较。

**专用 Worker。** [Worker 规则](../../adapters/browserless-execute/rules/dedicated.rs)确定生命周期和端口的顺序，检查每个脚本的来源并在没有来源时给出原因，列出全局操作，并决定该 Worker 是否为安全上下文。规则在不运行拒绝值代码的情况下选择描述文字。宿主保留 VM 上下文、消息和 Promise。分别在 HTTPS 页面和普通 HTTP 页面中从 blob 启动 Worker，并将 `isSecureContext` 与页面比较。运行 `cargo test --locked -p dui-render-browserless --test dedicated_workers`。

**应用错误。** [堆栈过滤器](../../adapters/browserless-execute/application_stack.rs) 从文档和服务器调用栈中移除工作线程的栈帧。只有加载器能确认依赖项缺失。将导入失败与具有相同消息的应用异常进行比较。[文档规则](../../adapters/browserless-execute/rules/error.rs) 区分两者的来源。

**运行输入。** [文档选项](../../adapters/browserless-execute/rules/options.rs) 选取重复参数中首次出现的值。用缺失值和重复值检查选定的视口及执行模式。宿主在原运行时中解析路径并转换数值。

**布局读取。** 打开页面并测量子元素，在同一路径替换该元素后再次保存。将新报告与从头执行的结果进行比较。[读取记录](../../adapters/browserless-execute/rules/readback.rs)保留未知读数的原始顺序，并移除已失效的查询。路径可用于请求测量。[快照规则](../../adapters/browserless-execute/rules/rectangles.rs)要求先取得当前文档的证据，再复用坐标。要区分测量值为零、缺少布局框和无法读取响应这三种情况。

**几何与观察器。** 宿主持有运行中的元素，并按顺序调用访问器和回调。Rust 选择[矩形或度量值](../../adapters/browserless-execute/rules/geometry.rs)，计算[文本估计值和支持的 SVG 边界](../../adapters/browserless-execute/rules/measurement.rs)，并检查[滚动位置](../../adapters/browserless-execute/rules/scroll.rs)。曲线路径指令缺少实测极值时，边界保持未知。比较滚动、样式变更以及回调替换目标前后的[相交](../../adapters/browserless-execute/rules/intersection.rs)和[尺寸变化](../../adapters/browserless-execute/rules/resize.rs)通知。等待中的测量无法证明已观察到的转换。

**记录时间。** [时间选项](../../adapters/browserless-execute/rules/moments.rs) 排除仍有未完成工作的时刻及所有后续时刻。已完成的运行超出选项上限时，确认保留了最后一次观测。运行未完成时，检查最早完成的观测和截断报告。

**虚拟队列。** [Rust 队列](../../adapters/browserless-execute/rules/tasks.rs) 根据截止时间、优先级和插入顺序安排工作。[执行控制器](../../adapters/browserless-execute/rules/tasks/drive.rs) 选择下一个回调、焦点检查或快照。调用回调前，它用原句柄将重复计时器重新入队。Promise 的后续操作可以取消该句柄。达到执行上限时，报告会保留待处理的任务。[交付记录](../../adapters/browserless-execute/rules/delivery/batch.rs) 将已完成和已取消的事件与待处理的任务引用分开，记录时间和发生序号，不暴露请求路径或数据。工作线程宿主保留运行中的回调、对象和观察器，在调用方的执行域中转换值并执行所请求的操作。即使监听器恢复了原来的焦点，也要先运行焦点检查期间排入队列的 Promise 任务，再选择下一个计时器。每次检查一个文档的焦点时，重复操作和总操作次数各增加一次。每轮默认最多执行 512 次重复操作和 8192 次操作。监听器可以再次请求检查。如果达到任一上限，队列会保留预定时间并报告待处理的工作。更早的焦点检查仍可取消已达到调用链上限的计时器。检查本身不推进虚拟时钟。稳定后监听器及其后续 Promise 任务修改的内容在合并文档中仍标记为依赖时间。如果在计时器出队之后、回调开始之前快照失败，交付记录便不能用于重放。检查页面和框架中的计时器脚本、频道顺序及重放后的恢复。

若在已观察的时刻发生焦点变化，最后一次焦点检查会等待监听器的 Promise 任务完成，再更新同一时刻的画面。重新打开该时刻时应显示相同的变化。单独的观察器在焦点检查和计时器回调之间持续观察影子根。脱离文档的影子树的变更记录不会推迟画面稳定的时间。宿主重新连接后，观察器会再次计入变更。处理已记录的响应时或随后检查焦点时，blur 监听器都可以主动取消待处理的请求。两条路径都会以指定的原因拒绝请求。如果较晚的计时器触发了无响应请求的超时，该请求仍保持待处理状态。参见[焦点用例](../../crates/dui-render-browserless/src/tests/scheduling/focus.rs)。

**操作之间的回放。** 启动一个计时器，然后在排队的事件执行前关闭消息端口。将下一屏可用的操作与全新运行的结果比较。[消息规则](../../adapters/browserless-execute/rules/posting.rs)在投递时再次检查接收端口。[稳定规则](../../adapters/browserless-execute/rules/settling.rs)在各步骤之间处理宿主回调和计时器，并在步骤失败时保留最后一次完成的观测。一次探测最多执行 128 个操作。

**回放目标。** [遍历规则](../../adapters/browserless-execute/rules/document/survey.rs)限制对实时树的一次遍历，决定哪些 id 可以标识目标，并按原因统计未列出的元素。[样式规则](../../adapters/browserless-execute/rules/document/painted.rs)根据计算值判断可见性、裁剪和遮挡，[手势规则](../../adapters/browserless-execute/rules/document/gesture.rs)选择每个事件及其特性。宿主遍历树、测量盒子并派发事件。在页面中再添加一个 id 相同的元素，检查其目标是否从该 id 变为树中的位置。

**打开和跟随的页面。** [页面规则](../../adapters/browserless-execute/rules/page.rs)确定启动步骤的顺序及其失败，将脚本对应到所提供的文件，识别更新客户端的消息，并决定登录表单能否提交以及提交的结果。宿主保留元素、Promise 和表单值。让一个启动步骤失败，检查报告是否指出该步骤，以及之后的脚本是否都没有运行。

**计时和动画。** [计时查询](../../adapters/browserless-execute/rules/user_timing.rs)读取尚未清除的最新标记。页面的访问器可以在查询过程中改变记录。[脚本动画规则](../../adapters/browserless-execute/rules/effects.rs)计算偏移量、生成关键帧并决定完成后保留哪些效果。[轨道规则](../../adapters/browserless-execute/rules/effects/track.rs)将不透明度关键帧转换为用于采样的数值。提前结束动画，再次打开之前的画面。检查该画面记录的开始时间是否保持不变。活动的 Promise、访问器、信号和事件目标保留在原来的 JavaScript 执行域中。
