# dui

[English](README.md) | 简体中文 | [한국어](README.ko.md)

dui 从构建产物或运行中的本地服务器生成界面状态图。网页路径在无浏览器环境中执行构建后的 JavaScript 并读取编译后的 CSS。可以先显示标明来源的静态预览。GPUI 绘制模型，按需另行截图验证像素。

[路线图](docs/zh-CN/roadmap.md) · [支持范围](docs/zh-CN/supported-frameworks.md) · [变更记录](docs/zh-CN/changelog.md)

## 安装

[安装脚本](scripts/install)在 macOS（Apple silicon 或 Intel）和 Linux（使用 glibc 2.39 或更高版本的 x86_64）上通过 curl 下载最新发布的稳定版本，验证压缩包的 SHA-256 校验和后再安装。如果没有发布版安装脚本或目标平台不受支持，则使用 Git 和 C 工具链从最新稳定标签或 `main` 构建。源码构建可临时下载 Rust 和 Node.js 26 工具链。通过 `DUI_INSTALL_DIR` 可更改默认安装目录 `~/.local/bin`。

```sh
curl -fsSL https://dui.sh/install | sh
```

在 Web 项目中运行 `dui map .` 时，`PATH` 中需要有 Node.js 26。安装脚本会在完成后删除临时下载的工具链。

安装脚本会嵌入 `dui open --no-open` 所需的 GPUI WebAssembly 查看器。从源码构建时，脚本会按需通过 rustup 为当前 Rust 工具链添加 `wasm32-unknown-unknown` 目标，并临时构建 Trunk 0.22.2。要复用已有资源包，请将`DUI_GPUI_WEB_DIR` 指向[本地构建](docs/zh-CN/render-gpui.md#serve-a-saved-run)。如需禁用源码编辑，在仓库中运行 `DUI_VIEWER_ONLY=1 sh scripts/install`。

<a id="first-run"></a>

## 生成界面地图

从已安装依赖的 Vite 项目开始，例如[开关示例](fixtures/toggle)。先构建客户端，让 dui 读取编译后的 CSS 并执行应用。在项目根目录运行以下命令。

<!-- quickstart:first-run -->
```sh
dui --version
dui map .
dui open --no-open
```

`dui map` 无需启动浏览器即可保存界面地图。打开查看器命令输出的本地网址来检查地图。在终端按 Ctrl+C 停止服务。如有现成的静态构建，可指定输出目录。

<!-- quickstart:static -->
```sh
dui map . --build-dir dist
```

用 `dui check-ts .` 检查项目编译器，用 `dui scan .` 查看编译器提供的信息。连接正在运行的开发服务器时，参阅[本地查看器](docs/zh-CN/web-viewer.md#local-viewer)。

<a id="first-capture"></a>

## 可选的像素验证

捕获界面需要 Chrome 或 Chromium。在 `dui.json` 中指定界面就绪时能匹配的选择器。

<!-- quickstart:manifest -->
```json
{ "readySelector": "main h1" }
```

使用 `dui map . --capture` 捕获已规划的界面，或使用 `dui run . dui.json` 运行指定场景。如果捕获返回退出码 5，请检查输出目录中的 `report.json`。

[捕获设置与 CLI/MCP 参考（英文）](docs/reference.md) · [npmgraph 示例](examples/npmgraph/README.md) · [架构](docs/zh-CN/architecture.md) · [贡献指南](CONTRIBUTING.md)

## 许可证

采用 Open-Core 模式：

- 核心部分（`ee/` 目录之外）：[Apache License 2.0](LICENSE) — CLI、MCP 服务器、本地 SQLite 存储、内置 Web 查看器与本地 GPUI 桌面查看器。
- 企业版（`ee/`）：[dui Enterprise License](ee/LICENSE) — 面向团队与企业的商业功能（审计日志、SSO/RBAC、远程团队同步等）。详见 [ee/README.md](ee/README.md)。
