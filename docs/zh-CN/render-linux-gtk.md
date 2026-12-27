> 仅用于可选参考验证。默认查看器使用 GPUI。参见[运行约定](roadmap.md)。

# Linux GTK 渲染器（dui 0.4）

[English](../en/render-linux-gtk.md) | 简体中文 | [한국어](../ko/render-linux-gtk.md)


> **过期翻译提示**：英文原文已更新共享布局模式说明和表单控件 `appearance` 规则；请以[英文原文](../en/render-linux-gtk.md)为准。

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
- `tools/gtk_native.py` 构建真实的 GTK widget 树。`Gtk.Widget` 尺寸请求、margin、对齐、visibility、expansion、opacity，以及 `Gtk.Box`、`Gtk.Grid`、`Gtk.Overlay` 和通过 `Gtk.CssProvider` 应用的 GTK CSS 共同产生布局与绘制。GTK/GSK 在官方 Linux 环境中光栅化已 realize 的窗口。
- `tools/generate_fixtures.py` 写入符合 schema 的模型 JSON 和单独的 `.assert.json` 像素断言。
- `tools/gtk_batch.py` 在容器内渲染 fixture 并执行断言。
- `tools/generate_column.py` 写入平台列。

## 当前覆盖率

当前列报告 1382 个格子中 427 个受支持。其余 955 个以 `not-implemented` 明确标记为不支持。`unresolved` 占位格子按设计不计入支持。当前支持集包含通过自动 GTK 像素检查的 length、clamp、spacing、sizing constraint、background、border-width、border-radius、border-color、display、flex direction、flex alignment、nowrap 行为、order、growth、flex basis、opacity 和 foreground color fixture。

## 布局路径

几何由 GTK widget layout 产生，而不是由适配器计算 frame。适配器只把 `rem`、`em`、viewport 单位、`sp`、百分比和 `clamp` 解析为 GTK logical pixel 数值，再把这些数值交给 native API：`Gtk.Widget.width-request`/`height-request`、widget margin、`halign`/`valign`、`hexpand`/`vexpand`、visibility、`Gtk.Box` orientation/spacing、`Gtk.Grid.attach`、`Gtk.Overlay`，以及通过 `Gtk.CssProvider` 应用的 GTK CSS `min-width`/`min-height`、padding、border、radius、background、color 和 font 属性。

当前支持集中唯一的 custom-layout 例外是 `max-width` 和 `max-height`。GTK 4 没有对应的 native API，因此这些格子使用文档化的 custom `Gtk.LayoutManager`，其 mapping 也按要求明确写出这一点。positive `wrap` 和加权 flex `shrink` 仍不支持，因为证明截图表明 `Gtk.FlowBox`/`Gtk.Box` 不能复现所需的 CSS-flex 几何；不会把它们虚假标记为支持。

这还不是完整的 dui 0.4 完美支持。除 foreground color 以外的文本布局、通用 grid track sizing、transform、motion、role、`when`、阴影、overflow、表格布局、书写方向、isolation、positive wrapping、weighted shrink 以及大多数关键字和值类型格子仍需要实现和官方渲染器证明。
