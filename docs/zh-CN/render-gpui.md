# GPUI 渲染器

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)
> **过期翻译占位**：本文档自英文版共享布局更新后尚未同步。请以[英文原文](../en/render-gpui.md)为准；英文是权威来源。
>
> 2026-12-18：英文版新增决定：渲染器与整个查看器（地图、卡片、侧边栏、检查器）是同一个 GPUI 应用，桌面端原生运行，浏览器中以 WebAssembly 运行；GPUI 只在 `dui-layout` 计算的位置绘制。另新增决定：原生技术栈也以无需模拟器的官方工具链执行为目标（#1493、#1494、#1495）。本译文尚未同步。

> 状态：dui 0.4 G3 实验实现。1382 个单元中 377 个已有官方渲染器证明，1005 个仍为 unsupported。

GPUI 渲染器适配器是 [`adapters/render-gpui/`](../../adapters/render-gpui/) 中的独立 Rust crate。它读取 schema v1 源模型，并用 Zed 的官方 UI 框架 GPUI 绘制。证明路径在 macOS 上打开真实可见的 GPUI 窗口，直接识别该进程拥有的窗口，用 macOS `screencapture` 捕获该窗口，将 PNG 转换为 sRGB，并检查捕获比例下的精确像素断言。它不是 GPUI 绘制的重新实现，也不属于默认 `dui` 渲染路径。

## 渲染器环境

| 项目 | 记录值 |
|---|---|
| 渲染器 | GPUI（`zed-industries/zed`，crates.io `gpui`） |
| crate 版本 | `gpui 0.2.2` |
| 源修订 | `69e2130295c2649963eb639fc70b4f2ee8ea1624` |
| OS | macOS 26.5.2 (25F84) |
| SDK / 工具链 | Xcode 26.6 (17F113)、rustc 1.93.1、cargo 1.93.1 |
| GPU / 显示器 | Apple M1 Pro、Metal 4、内建 Liquid Retina XDR 3456×2234 Retina、backing scale factor 2.0 |
| 捕获视口输入 | 390×844 和 1440×920 logical pixels |
| 捕获 backing 尺寸 | 记录比例下为 780×1688 和 2880×1840 pixels |
| 字体比例 | fixture 输入；默认 1.0 |

## 当前单元结果

完整生成的清单包含 **1382 个单元**。单元标识符采用共享的 Android 清单约定，包括 `tracks:fr`、`tracks:auto`、`tracks:min-content` 和 `tracks:max-content`，而不是合并的 track keyword 单元。[`rules/render/gpui.json`](../../rules/render/gpui.json) 当前记录 **supported 377 个**、**unsupported 1005 个**。

| unsupported 原因 | 数量 |
|---|---:|
| `no-official-renderer-proof` | 33 |
| `not-implemented` | 972 |
| **unsupported 合计** | **1005** |

只有 fixture 在 390×844 和 1440×920 两种尺寸下都通过的单元才标记为 `supported`。通过的证明表示 exact window capture 具有预期 backing 尺寸，并且每个 assertion sample 与预期 sRGB 颜色的 RGB 通道最大差值不超过 2。geometry assertion 用 logical geometry 表示，采样前乘以记录的 backing scale factor 2。每个被断言的 edge 在该比例下精确夹紧：最后一个 inside backing pixel 与第一个 outside backing pixel 是相邻 sample。

当前证明范围有意保持狭窄。它覆盖 width、height、width/height min/max constraint、LTR fixture 方向中的 logical row/column padding 和 margin、flex gap，以及一个 sRGB background-color fixture 的 length 与 clamp 解析。它不表示支持 shorthand、intrinsic sizing keyword、RTL、grid track、transform、interaction 或 motion。

## 命令

```sh
node adapters/render-gpui/scripts/generate-cell-fixtures.mjs
node adapters/render-gpui/scripts/check-fixtures.mjs
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml
GPUI_PROOF_CONCURRENCY=4 node adapters/render-gpui/scripts/run-cell-proof.mjs
node adapters/render-gpui/scripts/check-cell.mjs --cell style.width=length:px
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs
```

证明输出文件是 `adapters/render-gpui/target/` 下的构建产物，不会提交。已提交的 fixture、断言、check 命令和 column 条目是可重复的证明输入。

## 已知实现缺口

- GPUI 提供基于 Taffy 的 flexbox/grid 子集，但不是浏览器 CSS 引擎。源模型中的许多 CSS-like 值没有直接的 GPUI API，必须先由适配器精确实现。
- 一般 paint-order transform、RTL writing direction、独立 per-edge border style、dotted/dashed/double/groove/ridge/inset/outset border、table display、fixed/sticky positioning、backdrop blur、点阵背景、box-shadow parsing、letter spacing、独立 line spacing、optical font sizing、isolation、interaction condition 和 motion playback 尚未证明。
- logical margin 和 padding 目前只在 LTR fixture 方向中证明。RTL 正确性在单独实现并证明之前仍为 unsupported。
- 除非单个单元条目另有说明，grid track list、`minmax`、intrinsic sizing keyword、大多数 keyword 值、token inheritance/unresolved 行为、依赖状态的 `when` 条件、role、layer 和 motion 仍为 unsupported。
