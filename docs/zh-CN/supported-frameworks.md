[English](../en/supported-frameworks.md) | 简体中文 | [한국어](../ko/supported-frameworks.md)

> ⚠️ 本译文可能已过时，请以[英文原文](../en/supported-frameworks.md)为准。

# dui 可以分析和渲染什么

本页说明各项工作流程。框架演示用于展示操作，不计入 [Web 支持判定](roadmap.md#web-qualification)。所有公共 Web API 和功能都需要独立的[行为验证证据](platform-inventory.md#web-api)。目前尚无平台满足发布条件。

此表描述 `main` 开发版。默认安装请先运行[经过验证的首次捕获](../../README.zh-CN.md#first-run)，并在选择开发版命令前确认显示的版本。

提取类型时，dui 查询项目自己的官方编译器。绘制界面地图时，也可以通过平台渲染器观察运行中的应用。同一项目可以单独或同时使用这两条路径。[架构](architecture.md) · [界面地图约定](web-viewer.md)

| 任务 | 输入与结果 | 验证依据 |
|---|---|---|
| 提取有类型的 UI 状态 | `dui scan` 读取项目的 TypeScript 程序。规则匹配特定符号，根据编译器提供的类型提取状态槽、路由参数等信息。 | [提取器](../../crates/dui/src/typescript/extract.rs) · [规则检查](../../tools/check/examples/cli-cases/rules.rs) |
| 绘制可访问的网页 | 向 `dui map` 提供本地 URL（`--url`）或静态构建目录（`--build-dir`）。dui 不启动浏览器，沿服务器发送的 HTML 中的同源链接访问页面；使用 `--capture` 时，Chromium 沿渲染后页面的链接访问，并按指定宽度捕获。运行中的 Angular 应用可以使用 URL。静态构建路径使用 Vue Router、SvelteKit、Astro 和 Preact 的构建产物进行检查。 | [URL 检查](../../tools/check/examples/cli-cases/map_url.rs) · [构建产物检查](../../tools/check/examples/cli-cases/frameworks.rs) |
| 为没有构建的 Astro 应用生成地图 | 没有 `dist/` 时，`dui map` 会列出 `src/pages` 中的页面文件（`.astro`、`.md`、`.mdx`、`.html`）。**会出现的内容：** 每个固定地址的页面有一个屏幕，每个带参数的页面文件有一个屏幕。使用 `--server` 时，固定页面显示开发服务器发送的内容。没有服务器时，其卡片处于等待状态并显示 `No build and no server`。**不会出现的内容：** `getStaticPaths` 返回的地址，因为 dui 不运行它。使用 `--server` 时，卡片可以使用已加载页面中的链接。没有匹配链接时，卡片会说明地址未知的原因。`public/` 中的文件和集成添加的页面不会列出。对于 Astro 配置中的 `srcDir`、`base`、`trailingSlash` 和 `i18n`，dui 会提示一次未读取。构建完成后会出现其全部页面，地图打开期间也是如此。 | [页面读取器](../../crates/dui/src/astro_map/source_pages.rs) · [测试](../../crates/dui/src/astro_map/tests.rs) |
| 清点框架路由 | 在默认的无浏览器地图中，SvelteKit 项目会求值构建生成的路由清单，Angular 项目会执行其延迟加载的路由配置。两者都在项目的构建工具链产出构建产物之后，于 dui 受限的无浏览器 worker 中进行。如果 Angular 项目带有 `@angular/compiler`，它会先于路由加载，因为含有注入式守卫的路由文件会导入 npm 以部分编译形式发布的包。`source-model.json` 记录确切路由和参数化路由、可证明的源组件以及布局链。无法解析的组件会明确保留，声明的重定向作为重定向边显示在目标卡片上，通配路由记为诊断信息。在语言适配器出现之前，模板展开仍是占位符。 | [路由清单适配器](../../crates/dui/src/route_inventory.rs) · [回归测试](../../crates/dui/tests/framework_route_inventory/main.rs) |
| 查找原生界面声明 | `dui map` 用项目的 TypeScript 工具读取 React Navigation 和 Expo Router 声明，用 Dart 分析器读取 Flutter 路由。在装有 Xcode 的 macOS 上通过应用的索引库与 swift-syntax 读取 SwiftUI 屏幕（[规则](roadmap.md#swiftui-screen-discovery)，实验性）。每张卡片指向源码位置。此步骤无需设备，捕获尝试次数为零。 | [发现适配器](../../adapters/native-map) · [开源应用检查](../../tools/check/examples/cli-cases/native.rs) |
| 从源码预览原生组件 | `dui map` 提供有限的 UI 基元，使用 `swiftc` 或 `kotlinc` 编译 SwiftUI 或 Compose 组件。它保存观察到的状态和开关；遇到不支持的调用时保存原因。查看器目前还不显示这些内容（[#2781](https://github.com/de-novo/dui/issues/2781)）。另有工具可生成独立的 HTML 文件。 | [状态记录](../../crates/dui/src/native_map/previews/scene.rs) · [状态检查](../../tools/check/examples/cli-cases/components.rs) · [HTML 导出工具](../../scripts/source-preview.mts) · [HTML 检查](../../scripts/check-source-preview.mts) · [地图工作流](web-viewer.md#portable-source-map) |
| 捕获原生移动界面 | Android 使用已连接的设备或模拟器。iOS 使用安装在 macOS 模拟器上的应用构建。用 `dui map attach` 将录制的 PNG 关联到源码卡片。导入的格子保持未验证（`unverified`），已验证覆盖率不增加。 缺少捕获所需的运行环境时，相应格子标为无法渲染（`unrenderable`）并记录原因。 | [Compose 模拟器检查](../../tools/check/examples/cli-cases/compose.rs) · [iOS 模拟器检查](../../.github/workflows/ios-simulator.yml) · [录制关联检查](../../tools/check/examples/cli-cases/native.rs) |
| 捕获桌面或终端界面 | GPUI 示例渲染已声明的状态并记录元素树。Electron 宿主通过 Chromium 捕获 Web 渲染进程的内容，可配置 IPC 模拟。命令在伪终端运行后得到字符网格和 PNG。 | [GPUI](../../tools/check/examples/gpui-kit/capture.rs) · [Electron](../../tools/check/examples/cli-cases/electron.rs) · [终端](../../tools/check/examples/cli-cases/terminal.rs) |

## 库规则的作用

例如，TypeScript 规则将 Zustand 的 `create` 识别为状态存储，将 Zod 的 `object` 识别为模式。各次调用的类型由编译器提供。仅凭安装了某个包，无法判断界面使用了哪个状态。内置规则列出了具体的包和符号，项目可以通过 `rulePacks` 添加自己的规则。[内置规则](../../rules/web.json) · [清单参考](../reference.md)

实验性的 `@ui-sdk/core` 规则包通过项目的 TypeScript 编译器读取 `definePrimitive` 的状态对象形状和槽位 `present` 谓词。只有状态键经由 `usePrimitive` 选项连接到编译器可确认的 React 状态槽时，才会规划其结果。可解析的谓词子集是状态键本身、其否定，或与字符串、数字、布尔值、null 字面量的严格相等/不等比较。其他表达式保留在事实中并明确记录限制，不会猜测状态。如果受控状态未以这种方式连接，例如目前使用的 `createParts` JSX 简写，也会报告相应的规划限制。当前扫描读取项目源码中的 `definePrimitive` 对象字面量，不读取已安装 UI SDK 包中的实现体。UI SDK 尚无稳定主版本，因此其 `stacks.toml` 条目标记为实验性。[UI SDK 规则](../../rules/ui-sdk.json) · [基元检查](../../tools/check/examples/cli-cases/primitives.rs)

网页捕获取决于浏览器可以访问哪些页面。即使缺少模板语言的规则，Chromium 可以访问的页面也能出现在地图上。枚举隐藏路由、读取组件输入或根据类型规划状态，都需要相应的源码依据。需要登录或没有入站链接的页面可能需要提供会话或显式入口。[界面地图约定](web-viewer.md)

## 编译器与宿主要求

设计以官方 TypeScript 7 为目标。当前 CLI 也为官方稳定版 6.x 项目提供兼容路径。运行 `dui check-ts PROJECT` 可检查项目的编译器。TypeScript 扫描会检查已安装的 React 和 React DOM 稳定版 18+、Vite 7+，在使用 Next 宿主且已安装 Next.js 时检查 16+。规则所用库的版本可能产生诊断提示，扫描会继续。[编译器检查](../../crates/dui/src/cli.rs) · [扫描版本检查](../../crates/dui/src/typescript/versions.rs)

dui 用项目的 `node` 运行的内容需要 Node 22.20 或更高版本，或 24.4 或更高版本，包括无浏览器的页面执行、`dui map` 的路由构建和类型事实。页面 worker 读取 `vm` 模块的 `moduleRequests`，它在 22.20 和 24.4 中加入，Node 23 没有。项目自身的工具可能要求更高：Vite 8 标明 22.12，页面 worker 所含的 jsdom 31 标明 22.22.2 和 24.15。版本过旧时，原因会写明所需版本和找到的版本。[版本规则](../../crates/dui-render-browserless/src/node.rs)

`dui check-ts PROJECT` 通过 Rust 读取已安装的软件包清单并选择编译器，查找过程无需启动 Node。随后运行选定软件包的 `tsc --version`，并与安装信息核对。编译器启动程序可能需要 Node。TypeScript 6 包装程序仍用 Node 验证底层 API 版本。事实提取、语义、Vite 和原生适配器仍使用 Node 查找模块。若未安装编译器，命令会返回 `unsupported`，不会下载编译器。[查找代码](../../crates/dui-lang-typescript/src/discovery.rs) · [CLI 测试](../../crates/dui/tests/check_ts_cli.rs)

`dui toolchains` 报告已安装的 `tsc`、`rustc`、`go`、`swiftc`、`kotlinc`、`dart` 版本。探测成功说明工具可用。上表分别列出了事实提取、界面发现和渲染的验证依据。后续工作见路线图。[工具链探测](../../crates/dui-app/src/compiler_oracle.rs) · [路线图](roadmap.md)


## 语言适配器（默认流水线）

按[运行约定](roadmap.md)分别验证各平台可从构建或运行宿主取得的输入以及仅有静态依据的事实。

适配器负责映射：

- 将布局元素映射到模型中的布局类型
- 已声明状态和数据槽位
- 导航（路由、链接、目标）
- 将样式语法映射到中立样式属性（spacing、color、typography、radius、size、layout），并在 token 层保留 token 名称

样式难度：

- 已证明的源码事实、内联样式和标准 CSS declaration 可直接映射。在 Web 上，CSS 证据只能来自 compiled/built CSS artifact；任何样式库都没有 parser、palette 或 special case。
- 中等：主题、设计 token 和 CSS 变量根据定义文件解析。
- 困难：CSS 文件和 CSS Modules 需要层叠、优先级和媒体查询。由不使用浏览器的轻量 CSS 解析器做近似。运行时 CSS-in-JS 值按槽位处理。

默认适配器路径不得启动浏览器或仿真器，也不得用重型渲染器作为填补卡片的回退。见[绝不做的事](../en/architecture.md#never-default-path)。
