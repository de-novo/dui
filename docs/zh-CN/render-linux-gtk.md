# Linux GTK 渲染器（dui 0.4）

[English](../en/render-linux-gtk.md) | 简体中文 | [한국어](../ko/render-linux-gtk.md)

`adapters/render-gtk` 是 Linux GTK 的 dui 0.4 G3 适配器。它读取 schema-v1 源模型，并用 GTK 4 渲染技术绘制。平台支持只记录在 [`rules/render/gtk.json`](../../rules/render/gtk.json) 数据中，不修改共享 crate。

## 渲染器环境

| 项目 | 值 |
|---|---|
| 官方渲染器 | GTK 4，通过 `GskCairoRenderer` 渲染节点光栅化 |
| 容器镜像 | `debian:trixie-slim` |
| GTK | 4.18.6+ds-2 |
| Cairo | 1.18.4 |
| Pango | 1.56.3 |
| 显示 | 本地 Linux/aarch64 Docker 容器中的 Xvfb |
| 缩放因子 | 1 |
| fixture 字体缩放 | 1.5 |

最初实现使用的宿主机是 macOS arm64，不是 Linux，因此 GTK 在上面固定的本地容器中运行。不使用 Boat 或远程 VM。

## 运行检查

```sh
python3 adapters/render-gtk/tools/check.py
```

可用列文件中的准确命令重跑单个格子：

```sh
python3 adapters/render-gtk/tools/check.py --cell 'style.width=length:px'
```

检查会在需要时构建独立的 Rust 源模型验证器，用 `dui-core` 验证每个 fixture 模型，在需要时构建本地 GTK 镜像，以 390×844 和 1440×920 渲染每个 fixture，以 RGB 通道最大差 2 采样像素，验证列清单，并在任何失败时以非零状态退出。截图和最新机器可读结果写入不提交的 `adapters/render-gtk/.rendered/`。

## 架构

- `tools/cells.py` 从合并后的 schema 和 `dui-core` 验证探测生成完整的 1382 个格子清单。当前验证器拒绝 `tracks`/`transforms` 的三个 `inherit` 格子，但 0.4 格子契约要求保留，因此记录为不支持而不是隐藏。
- `tools/model-validator` 是有独立 workspace 和 lock 文件的 Rust crate，通过路径链接 `dui-core`。
- `tools/gtk_renderer.py` 实现适配器的确定性布局与绘制引擎，并在官方 Linux 环境中通过 GTK/GSK 光栅化。
- `tools/generate_fixtures.py` 写入符合 schema 的模型 JSON 和单独的 `.assert.json` 像素断言。
- `tools/gtk_batch.py` 在容器内渲染 fixture 并执行断言。
- `tools/generate_column.py` 写入平台列。

## 当前覆盖率

当前列报告 1382 个格子中 429 个受支持。其余 953 个以 `not-implemented` 明确标记为不支持。`unresolved` 占位格子按设计不计入支持。当前支持集包含通过自动 GTK 像素检查的 length、clamp、spacing、sizing constraint、background、border-width、border-radius、border-color、display、flex direction、flex alignment、wrapping、order、growth、shrinkage、flex basis、opacity 和 foreground color fixture。

这还不是完整的 dui 0.4 完美支持。文本布局、网格放置、transform、motion、role、`when`、阴影、overflow、表格布局、书写方向、isolation 以及大多数关键字和值类型格子仍需要实现和官方渲染器证明。
