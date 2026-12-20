# GPUI 渲染器
> 2026-12-20 · 本译文尚未同步 `?view=compare`/`?compare=` 深层链接、`dui open` 实时评论（`writableComments`）约定，以及 #1494 第 1–6 步结果、测量值与 Go 建议。请参阅[英文原文](../en/render-gpui.md)。
> 2026-12-20 · 本译文尚未同步 `dui open` 的 GPUI WebAssembly 包选择、Canvas 回退及本地归档加载说明。请参阅[英文原文](../en/render-gpui.md)。
> 2026-12-20 · 本译文尚未同步 Pages 演示切换至 GPUI WebAssembly 及优先加载展开模型的说明。请参阅[英文原文](../en/render-gpui.md)。

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> ⚠️ 本译文可能已过时，请以[英文原文](../en/render-gpui.md)为准。

> 状态：dui 0.4 G3 实验实现。1983 个单元中 368 个已有官方渲染器证明，1615 个仍为 unsupported。
>
> 目标角色（2026-12-18 决定）：此适配器是桌面和 Web 的 GPUI viewer 所使用的单一 GPUI renderer 的起点。GPUI 0.3 升级和 Web 构建在 [#1494](https://github.com/de-novo/dui/issues/1494) 中跟踪。
>
> 应用边界（2026-12-20 决定，[#1611](https://github.com/de-novo/dui/issues/1611)）：此渲染器在所有交互界面（`dui open`、`dui desktop`、`dui.sh/demo/`）上取代 HTML 近似渲染器和默认的捕获 PNG 卡片，并按 `dui-layout` 几何位置直接绘制带版本的源模型。只有静态的 `dui.sh` 落地页和文档页保持为 HTML。`--capture` PNG 仍是可选的像素验证证据。参见[路线图](roadmap.md#gpui-app-boundary)。

GPUI 渲染器适配器是 [`adapters/render-gpui/`](../../adapters/render-gpui/) 中的独立 Rust crate。它读取 schema v1 源模型，并用 Zed 的官方 UI 框架 GPUI 绘制。证明路径在 macOS 上打开真实可见的 GPUI 窗口，直接识别该进程拥有的窗口，用 macOS `screencapture` 捕获该窗口，将 PNG 转换为 sRGB，并检查捕获比例下的精确像素断言。它不是 GPUI 绘制的重新实现，也不属于默认 `dui` 渲染路径。

## 渲染器环境

| 项目 | 记录值 |
|---|---|
| 渲染器 | GPUI（`zed-industries/zed`，crates.io `gpui`） |
| crate 版本 | `gpui 0.3.0` |
| 源修订 | `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` |
| OS | macOS 26.5.2 (25F84) |
| SDK / 工具链 | Xcode 26.6 (17F113)、rustc 1.100.1、cargo 1.100.1 |
| GPU / 显示器 | Apple M1 Pro、Metal 4、内建 Liquid Retina XDR 3456×2234 Retina、backing scale factor 2.0 |
| 捕获视口输入 | 390×844 和 1440×920 logical pixels |
| 捕获 backing 尺寸 | 记录比例下为 780×1688 和 2880×1840 pixels |
| 字体比例 | fixture 输入；默认 1.0 |

## 当前单元结果

完整生成的清单包含 **1983 个单元**。单元标识符采用共享的 Android 清单约定，包括 `tracks:fr`、`tracks:auto`、`tracks:min-content` 和 `tracks:max-content`，而不是合并的 track keyword 单元。[`rules/render/gpui.json`](../../rules/render/gpui.json) 当前记录 **supported 368 个**、**unsupported 1615 个**。

| unsupported 原因 | 数量 |
|---|---:|
| `no-official-renderer-proof` | 41 |
| `not-implemented` | 1574 |
| **unsupported 合计** | **1615** |

只有 fixture 在 390×844 和 1440×920 两种尺寸下都通过的单元才标记为 `supported`。通过的证明表示 exact window capture 具有预期 backing 尺寸，并且每个 assertion sample 与预期 sRGB 颜色的 RGB 通道最大差值不超过 2。geometry assertion 是从同一次 fixture 运行导出的 shared `dui-layout` box tree 具体化的 probe recipe；fixture 只提供 node 标识符、颜色、文本和非布局 paint 输入等已声明事实。每个被断言的直线 edge 在记录的 backing scale factor 2 下精确夹紧：最后一个 inside backing pixel 与第一个 outside backing pixel 是相邻 sample。曲线 radius assertion 会求 elliptical border-edge equation，并比较距离 antialiased transition 足够远的 normal-offset inside/outside sample 的精确颜色。

当前证明范围有意保持狭窄。它覆盖 width、height、width/height min/max constraint、LTR fixture 方向中的 logical row/column padding 和 margin、flex gap、简单 flex container alignment/distribution/wrapping/growth、solid uniform border、包括 percentage radius 在内的 border radius、opacity、line-height 驱动的文本布局，以及一个 sRGB background-color fixture 的 length 与 clamp 解析。border-width 和 border-color fixture 显式声明 `borderStyle: solid`，因为这些单元测试的是宽度或颜色，而不是缺失样式时的行为。它不表示支持 shorthand、intrinsic sizing keyword、RTL、grid track、transform、interaction 或 motion。

## 结构

| 路径 | 用途 |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | 独立 crate manifest。它有自己的空 `[workspace]` table 和 lockfile。 |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | 实验性 GPUI model viewer。它打开真实窗口并渲染已实现子集；unsupported node 和 unresolved style 会成为可见 placeholder。 |
| [`adapters/render-gpui/src/bin/validate-fixture.rs`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | 使用 `dui-core` parsing 和 validation 的 canonical fixture validator。 |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | capture harness 使用的 schema v1 smoke fixture。 |
| [`adapters/render-gpui/fixtures/cells/`](../../adapters/render-gpui/fixtures/cells/) | 生成的 per-cell source-model fixture 和 capture assertion。 |
| [`adapters/render-gpui/scripts/cells.mjs`](../../adapters/render-gpui/scripts/cells.mjs) | 基于 merged schema，通过 probe canonical `dui-core` style validator 生成 canonical cell inventory。 |
| [`adapters/render-gpui/scripts/generate-cell-fixtures.mjs`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | 重新生成 per-cell fixture 和 assertion。 |
| [`adapters/render-gpui/scripts/generate-column.mjs`](../../adapters/render-gpui/scripts/generate-column.mjs) | 从 inventory 和 proof report 重新生成 `rules/render/gpui.json`。 |
| [`adapters/render-gpui/scripts/check-column.mjs`](../../adapters/render-gpui/scripts/check-column.mjs) | 根据 `rules/render/schema.json` 验证 column，并检查缺失、重复或额外 cell。 |
| [`adapters/render-gpui/scripts/check-fixtures.mjs`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | 用 canonical `dui-core` source-model parsing 和 validation 验证每个 fixture。 |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver。需要已构建的 fixture binary 和 Screen Recording 权限。 |
| [`adapters/render-gpui/scripts/window-id.swift`](../../adapters/render-gpui/scripts/window-id.swift) | 用于识别该进程拥有的屏幕上 GPUI 窗口的 CoreGraphics window-list probe。 |
| [`adapters/render-gpui/scripts/check-cell.mjs`](../../adapters/render-gpui/scripts/check-cell.mjs) | 在两个必需 viewport 尺寸下重新运行一个 cell proof。 |
| [`adapters/render-gpui/scripts/run-cell-proof.mjs`](../../adapters/render-gpui/scripts/run-cell-proof.mjs) | 运行所有生成的 cell proof，并写入 `target/cell-proof/report.json`。 |
| [`adapters/render-gpui/scripts/oracle-assertions.mjs`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | 在 pixel 检查前，根据 shared-layout evidence 将紧凑 probe recipe 具体化。 |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | 已捕获 PNG 的 pixel assertion runner：检查 exact dimension 以及默认 channel tolerance ≤ 2 的 RGB sample/region。 |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | GPUI platform column：以 JSON 数据记录 renderer 环境和全部 cell 结果。 |

## 命令

```sh
# Regenerate the per-cell fixtures and assertions.
node adapters/render-gpui/scripts/generate-cell-fixtures.mjs

# Validate all fixtures with dui-core.
node adapters/render-gpui/scripts/check-fixtures.mjs

# Build the standalone fixture crate and validator.
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml

# Run every generated proof. Adjust concurrency down on a busy machine.
GPUI_PROOF_CONCURRENCY=4 node adapters/render-gpui/scripts/run-cell-proof.mjs

# Re-run one cell proof exactly.
node adapters/render-gpui/scripts/check-cell.mjs --cell style.width=length:px

# Regenerate and validate the GPUI column.
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```

证明输出文件是 `adapters/render-gpui/target/` 下的构建产物，不会提交。已提交的 fixture、断言、check 命令和 column 条目是可重复的证明输入。

## shared layout 模式

自 shared-layout rollout（[layout](layout.md) §10）以来，viewer 使用 `dui-layout` 而不是自己的 Taffy tree 计算 geometry。文本用 GPUI 自己的 text system 测量，因此 measuring 和 painting 使用一致的字体。binary 在一次 canvas pass 中把每个 box 和 `textLines` fragment 绘制在精确的 shared-layout 坐标上——没有 re-layout、re-wrapping 或 re-alignment——并直接从 box tree 写入 `--bounds-out`。导出的 evidence 包含 resolved border/padding edge 和 node-relative text fragment，因此 proof probe 会从 renderer 实际绘制的同一 geometry 具体化。CSS-styled control 按 CSS box 绘制；native-looking chrome 仅限于没有 author box styling 且 `appearance` 不是 `none` 的 control。readiness line 报告 `layoutMode`（`shared` 或 `legacy`）以及 `glyphCoverage` object；后者统计固定 Hangul/CJK/emoji probe 以及所有 measured/painted run 中缺失的 `.notdef` glyph。`--layout-mode legacy` 为 before/after evidence 保留 rollout 前路径；当 shared layout 失败时，renderer 会输出 stderr warning 并 fallback 到该路径。与 legacy recorder 和 web oracle 一样，placeholder strip 不导出 geometry box。

此 rollout 中的 `dui-layout` 变更（additive、minimal）把 placeholder node 建模为 renderer 实际绘制的 canonical height-fixed single-line strip（`nowrap`、一个 12px line box 加上 4px vertical inset，总计 16px），因为 canonical strip 的内容使用 absolute positioning 且不会 wrap。

## 已知实现缺口

- GPUI 提供基于 Taffy 的 flexbox/grid 子集，但不是浏览器 CSS 引擎。源模型中的许多 CSS-like 值没有直接的 GPUI API，必须先由适配器精确实现。
- percentage border width 仍为 unsupported，因为 CSS Backgrounds 3 没有为 `<line-width>` 定义 percentage 基准，source model 也没有单独定义。
- `fontSize` 和 `color` glyph 单元仍未证明，因为确定性的 glyph-pixel sample 需要 shared font contract。line-height geometry 证明不能填补这一缺口。
- 一般 paint-order transform、RTL writing direction、独立 per-edge border style、dotted/dashed/double/groove/ridge/inset/outset border、table display、fixed/sticky positioning、backdrop blur、点阵背景、box-shadow parsing、letter spacing、独立 line spacing、optical font sizing、isolation、interaction condition 和 motion playback 尚未证明。
- logical margin 和 padding 目前只在 LTR fixture 方向中证明。RTL 正确性在单独实现并证明之前仍为 unsupported。
- 除非单个单元条目另有说明，grid track list、`minmax`、intrinsic sizing keyword、大多数 keyword 值、token inheritance/unresolved 行为、依赖状态的 `when` 条件、role、layer 和 motion 仍为 unsupported。
