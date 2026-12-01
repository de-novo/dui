# GPUI 渲染器

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> 状态：dui 0.4 G3 实验实现。由于这台机器没有足够的可用磁盘空间来构建 GPUI 依赖树并产生官方渲染器像素证据，目前没有任何受支持的渲染格子。

GPUI 渲染器适配器是 [`adapters/render-gpui/`](../../adapters/render-gpui/) 中的独立 Rust crate。它读取 schema v1 源模型，并使用 Zed 的官方 UI 框架 GPUI 绘制。预期证明路径是在 macOS 上使用 Metal 后端打开真实的 GPUI 窗口，再由平台捕获装置从该窗口捕获。这不是对 GPUI 绘制的重新实现，也不属于默认 `dui` 渲染路径。

## 渲染器环境

| 项目 | 记录值 |
|---|---|
| 渲染器 | GPUI (`zed-industries/zed`, crates.io `gpui`) |
| crate 版本 | `gpui 0.2.2` |
| 源码修订 | `69e2130295c2649963eb639fc70b4f2ee8ea1624` |
| OS | macOS 26.5.2 (25F84) |
| SDK / 工具链 | Xcode 26.6 (17F113), rustc 1.93.1, cargo 1.93.1 |
| GPU / 显示器 | Apple M1 Pro, Metal 4, 内置 Liquid Retina XDR 3456×2234 Retina, backing scale factor 2.0 |
| 捕获视口输入 | 390×844 和 1440×920 逻辑像素 |
| 字体缩放 | fixture 输入，默认 1.0 |

## 当前格子结果

完整生成的清单包含 **1,378 个格子**。在 [`rules/render/gpui.json`](../../rules/render/gpui.json) 中，这 1,378 个格子当前全部为 `unsupported`：

| 原因 | 数量 | 此处含义 |
|---|---:|---|
| `not-implemented` | 1,041 | 适配器尚没有该值或功能的实现路径。 |
| `no-official-renderer-proof` | 337 | 适配器有名义上的实现路径，但尚未在官方渲染器中完成构建、渲染、捕获和检查。 |
| **总计** | **1,378** | **0 个受支持** |

这个区分只表示实现进度，不是证明。没有任何格子标记为 `supported`。

## 布局

| 路径 | 用途 |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | 独立 crate 清单。它有自己的空 `[workspace]` 表和 lockfile。 |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | 实验性 GPUI 模型查看器。它打开真实窗口并绘制一个部分子集；不支持的节点和未解析样式会变成可见占位符。 |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | 捕获装置使用的 schema v1 冒烟 fixture。 |
| [`adapters/render-gpui/scripts/cells.mjs`](../../adapters/render-gpui/scripts/cells.mjs) | 根据合并后的 schema 和 `accepts` 值表生成标准格子清单。 |
| [`adapters/render-gpui/scripts/generate-column.mjs`](../../adapters/render-gpui/scripts/generate-column.mjs) | 重新生成 `rules/render/gpui.json`。 |
| [`adapters/render-gpui/scripts/check-column.mjs`](../../adapters/render-gpui/scripts/check-column.mjs) | 按 `rules/render/schema.json` 验证列，并检查缺失、重复或多余格子。 |
| [`adapters/render-gpui/scripts/check-fixtures.mjs`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | 按 `schemas/source-model.v1.schema.json` 验证 fixture JSON。 |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | 实验性 macOS 窗口捕获驱动。它需要已构建的 fixture 二进制文件和屏幕录制权限。 |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | 捕获 PNG 的像素断言运行器：检查精确尺寸和 RGB 采样/区域，默认通道容差 ≤ 2。 |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | GPUI 平台列：以 JSON 数据记录渲染器环境和所有格子结果。 |

## 命令

```sh
# 从标准格子清单重新生成 GPUI 列。
node adapters/render-gpui/scripts/generate-column.mjs

# 验证列 schema 和精确格子清单。
node adapters/render-gpui/scripts/check-column.mjs

# 按源模型 schema v1 验证适配器 fixture。
node adapters/render-gpui/scripts/check-fixtures.mjs

# 构建独立 fixture crate。可用磁盘不足时不要运行。
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml

# 构建成功后捕获冒烟 fixture。
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```

## 已知实现缺口

- GPUI crate 含有基于 Taffy 的 flexbox 和 grid 布局子集，但它不是浏览器 CSS 引擎。源模型中的许多类 CSS 值没有直接的 GPUI API，必须先由适配器精确实现其含义，然后才能判定。
- 一般 paint-order transform、RTL 书写方向、RTL 中逻辑边距、各边独立边框样式、dotted/dashed/double/groove/ridge/inset/outset 边框、table display 模式、fixed/sticky positioning、backdrop blur、点状背景、box-shadow 解析、letter spacing、独立 line spacing、字体光学尺寸、isolation、interaction 条件和 motion 播放都尚未证明。
- 捕获驱动使用固定的 macOS 屏幕区域。在像素断言可以作为证明之前，必须改成准确窗口识别或进一步收紧。
- 编写适配器时，此工作树只有约 3.8 GiB 可用磁盘。仓库指令要求在可用空间低于约 20 GB 时停止而不是填满磁盘，因此这里没有运行大型 GPUI 构建和真实捕获。
