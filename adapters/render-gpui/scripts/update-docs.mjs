#!/usr/bin/env node
// Updates the three renderer docs from the machine-readable GPUI column.

import fs from "node:fs";
import path from "node:path";
import { repoRoot } from "./cells.mjs";

const column = JSON.parse(fs.readFileSync(path.join(repoRoot, "rules/render/gpui.json"), "utf8"));
const total = column.cells.length;
const supported = column.cells.filter((cell) => cell.status === "supported").length;
const unsupported = total - supported;
const reasonCounts = new Map();
for (const cell of column.cells.filter((entry) => entry.status === "unsupported")) {
  reasonCounts.set(cell.reason, (reasonCounts.get(cell.reason) ?? 0) + 1);
}
const reasonRows = [...reasonCounts.entries()]
  .sort(([a], [b]) => a.localeCompare(b))
  .map(([reason, count]) => `| \`${reason}\` | ${count} |`)
  .join("\n");

function en() {
  return `# GPUI renderer

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> Status: dui 0.4 G3 experimental implementation. ${supported} of ${total} cells have official-renderer proof; ${unsupported} remain unsupported.

The GPUI renderer adapter is a standalone Rust crate in [\`adapters/render-gpui/\`](../../adapters/render-gpui/). It reads a schema v1 source model and draws it with GPUI, Zed's official UI framework. The proof path opens a real on-screen GPUI window on macOS, identifies that process-owned window directly, captures the window with macOS \`screencapture\`, converts the PNG to sRGB, and checks exact capture-scale pixel assertions. It is not a reimplementation of GPUI painting and it is not part of the default \`dui\` render path.

## Renderer environment

| Item | Recorded value |
|---|---|
| Renderer | GPUI (\`zed-industries/zed\`, crates.io \`gpui\`) |
| Crate version | \`gpui 0.2.2\` |
| Source revision | \`69e2130295c2649963eb639fc70b4f2ee8ea1624\` |
| OS | macOS 26.5.2 (25F84) |
| SDK / toolchain | Xcode 26.6 (17F113), rustc 1.93.1, cargo 1.93.1 |
| GPU / display | Apple M1 Pro, Metal 4, built-in Liquid Retina XDR 3456×2234 Retina, backing scale factor 2.0 |
| Capture viewport inputs | 390×844 and 1440×920 logical pixels |
| Capture backing size | 780×1688 and 2880×1840 pixels at the recorded scale factor |
| Font scale | Fixture input; default 1.0 |

## Current cell result

The complete generated inventory has **${total} cells**. The cell identifiers use the shared Android inventory convention, including \`tracks:fr\`, \`tracks:auto\`, \`tracks:min-content\`, and \`tracks:max-content\` rather than grouped track keyword cells. [\`rules/render/gpui.json\`](../../rules/render/gpui.json) currently records **${supported} supported** and **${unsupported} unsupported** cells.

| Unsupported reason | Count |
|---|---:|
${reasonRows}
| **Total unsupported** | **${unsupported}** |

Only a cell whose fixture passes at both 390×844 and 1440×920 is marked \`supported\`. Passing proof means that the exact window capture has the expected backing dimensions and every assertion sample matches its expected sRGB color with maximum RGB channel difference at most 2. Geometry assertions are expressed in logical geometry and multiplied by the recorded backing scale factor 2 before sampling. Every asserted edge is bracketed exactly at that scale: the last inside backing pixel and the first outside backing pixel are adjacent samples.

The current proof coverage is intentionally narrow. It covers exact length and clamp resolution for width, height, width/height min/max constraints, logical row/column padding and margins in the LTR fixture direction, flex gaps, and one sRGB background-color fixture. It does not imply support for shorthand values, intrinsic sizing keywords, RTL writing, grid tracks, transforms, interactions, or motion.

## Layout

| Path | Purpose |
|---|---|
| [\`adapters/render-gpui/Cargo.toml\`](../../adapters/render-gpui/Cargo.toml) | Standalone crate manifest. It has its own empty \`[workspace]\` table and lockfile. |
| [\`adapters/render-gpui/src/main.rs\`](../../adapters/render-gpui/src/main.rs) | Experimental GPUI model viewer. It opens a real window and renders the implemented subset; unsupported nodes and unresolved styles become visible placeholders. |
| [\`adapters/render-gpui/src/bin/validate-fixture.rs\`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | Canonical fixture validator using \`dui-core\` parsing and validation. |
| [\`adapters/render-gpui/fixtures/basic.json\`](../../adapters/render-gpui/fixtures/basic.json) | Schema v1 smoke fixture used by the capture harness. |
| [\`adapters/render-gpui/fixtures/cells/\`](../../adapters/render-gpui/fixtures/cells/) | Generated per-cell source-model fixtures and capture assertions. |
| [\`adapters/render-gpui/scripts/cells.mjs\`](../../adapters/render-gpui/scripts/cells.mjs) | Generates the canonical cell inventory from the merged schema and the \`accepts\` value table. |
| [\`adapters/render-gpui/scripts/generate-cell-fixtures.mjs\`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | Regenerates the per-cell fixtures and assertions. |
| [\`adapters/render-gpui/scripts/generate-column.mjs\`](../../adapters/render-gpui/scripts/generate-column.mjs) | Regenerates \`rules/render/gpui.json\` from the inventory and proof report. |
| [\`adapters/render-gpui/scripts/check-column.mjs\`](../../adapters/render-gpui/scripts/check-column.mjs) | Validates the column against \`rules/render/schema.json\` and checks for missing, duplicate, or extra cells. |
| [\`adapters/render-gpui/scripts/check-fixtures.mjs\`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | Validates every fixture with canonical \`dui-core\` source-model parsing and validation. |
| [\`adapters/render-gpui/scripts/capture.mjs\`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver. It requires a built fixture binary and Screen Recording permission. |
| [\`adapters/render-gpui/scripts/window-id.swift\`](../../adapters/render-gpui/scripts/window-id.swift) | CoreGraphics window-list probe used to identify the process-owned on-screen GPUI window. |
| [\`adapters/render-gpui/scripts/check-cell.mjs\`](../../adapters/render-gpui/scripts/check-cell.mjs) | Re-runs one cell proof at both required viewport sizes. |
| [\`adapters/render-gpui/scripts/run-cell-proof.mjs\`](../../adapters/render-gpui/scripts/run-cell-proof.mjs) | Runs all generated cell proofs and writes \`target/cell-proof/report.json\`. |
| [\`adapters/render-gpui/scripts/assert-capture.mjs\`](../../adapters/render-gpui/scripts/assert-capture.mjs) | Pixel assertion runner for captured PNGs: exact dimensions and RGB samples/regions with channel tolerance ≤ 2 by default. |
| [\`rules/render/gpui.json\`](../../rules/render/gpui.json) | The GPUI platform column: renderer environment plus all cell results as JSON data. |

## Commands

\`\`\`sh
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
node adapters/render-gpui/scripts/capture.mjs \\
  --input adapters/render-gpui/fixtures/basic.json \\
  --width 390 --height 844 \\
  --out adapters/render-gpui/target/basic-390x844.png
\`\`\`

Proof output files are build artifacts under \`adapters/render-gpui/target/\` and are intentionally not committed. The committed fixtures, assertions, check commands, and column entries are the repeatable proof inputs.

## Known implementation gaps

- GPUI has a Taffy-backed subset of flexbox and grid layout, but it is not a browser CSS engine. Many CSS-like values in the source model have no direct GPUI API and require exact adapter-level implementation before they can be considered.
- General paint-order transforms, RTL writing direction, independent per-edge border styles, dotted/dashed/double/groove/ridge/inset/outset borders, table display modes, fixed/sticky positioning, backdrop blur, dot-pattern backgrounds, box-shadow parsing, letter spacing, independent line spacing, optical font sizing, isolation, interaction conditions, and motion playback are not proven.
- Logical margins and padding are currently proven only in the LTR fixture direction. RTL correctness remains unsupported until separately implemented and proven.
- Grid track lists, \`minmax\`, intrinsic sizing keywords, most keyword values, token inheritance/unresolved behavior, state-dependent \`when\` conditions, roles, layers, and motion remain unsupported unless their individual cell entries say otherwise.
`;
}

function ko() {
  return `# GPUI 렌더러

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> 상태: dui 0.4 G3 실험 구현. ${total}개 셀 중 ${supported}개에 공식 렌더러 증명이 있고 ${unsupported}개는 아직 unsupported입니다.

GPUI 렌더러 어댑터는 [\`adapters/render-gpui/\`](../../adapters/render-gpui/)의 독립 Rust 크레이트입니다. 스키마 v1 소스 모델을 읽고 Zed의 공식 UI 프레임워크인 GPUI로 그립니다. 증명 경로는 macOS에서 실제 화면에 표시되는 GPUI 창을 열고, 해당 프로세스의 창을 직접 식별하고, macOS \`screencapture\`로 그 창을 캡처한 뒤 PNG를 sRGB로 변환하고 캡처 배율 기준 픽셀 assertion을 검사합니다. GPUI 페인팅을 재구현한 것이 아니며 기본 \`dui\` 렌더 경로에도 포함되지 않습니다.

## 렌더러 환경

| 항목 | 기록 값 |
|---|---|
| 렌더러 | GPUI (\`zed-industries/zed\`, crates.io \`gpui\`) |
| 크레이트 버전 | \`gpui 0.2.2\` |
| 소스 리비전 | \`69e2130295c2649963eb639fc70b4f2ee8ea1624\` |
| OS | macOS 26.5.2 (25F84) |
| SDK / 툴체인 | Xcode 26.6 (17F113), rustc 1.93.1, cargo 1.93.1 |
| GPU / 디스플레이 | Apple M1 Pro, Metal 4, built-in Liquid Retina XDR 3456×2234 Retina, backing scale factor 2.0 |
| 캡처 뷰포트 입력 | 390×844 및 1440×920 logical pixels |
| 캡처 backing 크기 | 기록 배율에서 780×1688 및 2880×1840 pixels |
| 폰트 배율 | fixture 입력; 기본값 1.0 |

## 현재 셀 결과

생성된 전체 인벤토리는 **${total}개 셀**입니다. 셀 식별자는 Android 인벤토리 규칙과 같으며 grouped track keyword 대신 \`tracks:fr\`, \`tracks:auto\`, \`tracks:min-content\`, \`tracks:max-content\`를 사용합니다. [\`rules/render/gpui.json\`](../../rules/render/gpui.json)은 현재 **supported ${supported}개**, **unsupported ${unsupported}개**를 기록합니다.

| unsupported 이유 | 개수 |
|---|---:|
${reasonRows}
| **unsupported 합계** | **${unsupported}** |

390×844와 1440×920 두 크기에서 fixture가 모두 통과한 셀만 \`supported\`로 표시합니다. 통과 증명은 exact window capture가 기대 backing 크기를 가지며 모든 assertion sample이 기대 sRGB 색과 RGB 채널 최대 차이 2 이하로 일치함을 뜻합니다. geometry assertion은 logical geometry로 표현하고 기록된 backing scale factor 2를 곱한 뒤 sample합니다. assertion된 모든 edge는 해당 배율에서 정확히 bracketing됩니다. 마지막 inside backing pixel과 첫 outside backing pixel이 인접 sample입니다.

현재 증명 범위는 의도적으로 좁습니다. width, height, width/height min/max constraint, LTR fixture 방향의 logical row/column padding 및 margin, flex gap, sRGB background-color fixture 하나에 대한 length와 clamp 해석만 다룹니다. shorthand, intrinsic sizing keyword, RTL, grid track, transform, interaction, motion 지원을 의미하지 않습니다.

## 명령

\`\`\`sh
node adapters/render-gpui/scripts/generate-cell-fixtures.mjs
node adapters/render-gpui/scripts/check-fixtures.mjs
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml
GPUI_PROOF_CONCURRENCY=4 node adapters/render-gpui/scripts/run-cell-proof.mjs
node adapters/render-gpui/scripts/check-cell.mjs --cell style.width=length:px
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs
\`\`\`

증명 출력은 \`adapters/render-gpui/target/\` 아래의 빌드 산출물이며 커밋하지 않습니다. 커밋된 fixture, assertion, check 명령, column 항목이 반복 가능한 증명 입력입니다.

## 알려진 구현 공백

- GPUI는 Taffy 기반 flexbox/grid 일부를 제공하지만 브라우저 CSS 엔진이 아닙니다. 소스 모델의 여러 CSS-like 값은 GPUI API에 직접 대응하지 않으므로 먼저 어댑터 수준에서 정확히 구현해야 합니다.
- 일반 paint-order transform, RTL writing direction, 독립 per-edge border style, 점선/파선/이중선/groove/ridge/inset/outset border, table display, fixed/sticky positioning, backdrop blur, 점 패턴 배경, box-shadow parsing, letter spacing, 독립 line spacing, optical font sizing, isolation, interaction condition, motion playback은 증명되지 않았습니다.
- logical margin과 padding은 현재 LTR fixture 방향에서만 증명되었습니다. RTL 정확성은 별도로 구현하고 증명하기 전까지 unsupported입니다.
- 개별 셀 항목이 달리 말하지 않는 한 grid track list, \`minmax\`, intrinsic sizing keyword, 대부분의 keyword 값, token inheritance/unresolved 동작, 상태 의존 \`when\` 조건, role, layer, motion은 unsupported입니다.
`;
}

function zh() {
  return `# GPUI 渲染器

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> 状态：dui 0.4 G3 实验实现。${total} 个单元中 ${supported} 个已有官方渲染器证明，${unsupported} 个仍为 unsupported。

GPUI 渲染器适配器是 [\`adapters/render-gpui/\`](../../adapters/render-gpui/) 中的独立 Rust crate。它读取 schema v1 源模型，并用 Zed 的官方 UI 框架 GPUI 绘制。证明路径在 macOS 上打开真实可见的 GPUI 窗口，直接识别该进程拥有的窗口，用 macOS \`screencapture\` 捕获该窗口，将 PNG 转换为 sRGB，并检查捕获比例下的精确像素断言。它不是 GPUI 绘制的重新实现，也不属于默认 \`dui\` 渲染路径。

## 渲染器环境

| 项目 | 记录值 |
|---|---|
| 渲染器 | GPUI（\`zed-industries/zed\`，crates.io \`gpui\`） |
| crate 版本 | \`gpui 0.2.2\` |
| 源修订 | \`69e2130295c2649963eb639fc70b4f2ee8ea1624\` |
| OS | macOS 26.5.2 (25F84) |
| SDK / 工具链 | Xcode 26.6 (17F113)、rustc 1.93.1、cargo 1.93.1 |
| GPU / 显示器 | Apple M1 Pro、Metal 4、内建 Liquid Retina XDR 3456×2234 Retina、backing scale factor 2.0 |
| 捕获视口输入 | 390×844 和 1440×920 logical pixels |
| 捕获 backing 尺寸 | 记录比例下为 780×1688 和 2880×1840 pixels |
| 字体比例 | fixture 输入；默认 1.0 |

## 当前单元结果

完整生成的清单包含 **${total} 个单元**。单元标识符采用共享的 Android 清单约定，包括 \`tracks:fr\`、\`tracks:auto\`、\`tracks:min-content\` 和 \`tracks:max-content\`，而不是合并的 track keyword 单元。[\`rules/render/gpui.json\`](../../rules/render/gpui.json) 当前记录 **supported ${supported} 个**、**unsupported ${unsupported} 个**。

| unsupported 原因 | 数量 |
|---|---:|
${reasonRows}
| **unsupported 合计** | **${unsupported}** |

只有 fixture 在 390×844 和 1440×920 两种尺寸下都通过的单元才标记为 \`supported\`。通过的证明表示 exact window capture 具有预期 backing 尺寸，并且每个 assertion sample 与预期 sRGB 颜色的 RGB 通道最大差值不超过 2。geometry assertion 用 logical geometry 表示，采样前乘以记录的 backing scale factor 2。每个被断言的 edge 在该比例下精确夹紧：最后一个 inside backing pixel 与第一个 outside backing pixel 是相邻 sample。

当前证明范围有意保持狭窄。它覆盖 width、height、width/height min/max constraint、LTR fixture 方向中的 logical row/column padding 和 margin、flex gap，以及一个 sRGB background-color fixture 的 length 与 clamp 解析。它不表示支持 shorthand、intrinsic sizing keyword、RTL、grid track、transform、interaction 或 motion。

## 命令

\`\`\`sh
node adapters/render-gpui/scripts/generate-cell-fixtures.mjs
node adapters/render-gpui/scripts/check-fixtures.mjs
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml
GPUI_PROOF_CONCURRENCY=4 node adapters/render-gpui/scripts/run-cell-proof.mjs
node adapters/render-gpui/scripts/check-cell.mjs --cell style.width=length:px
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs
\`\`\`

证明输出文件是 \`adapters/render-gpui/target/\` 下的构建产物，不会提交。已提交的 fixture、断言、check 命令和 column 条目是可重复的证明输入。

## 已知实现缺口

- GPUI 提供基于 Taffy 的 flexbox/grid 子集，但不是浏览器 CSS 引擎。源模型中的许多 CSS-like 值没有直接的 GPUI API，必须先由适配器精确实现。
- 一般 paint-order transform、RTL writing direction、独立 per-edge border style、dotted/dashed/double/groove/ridge/inset/outset border、table display、fixed/sticky positioning、backdrop blur、点阵背景、box-shadow parsing、letter spacing、独立 line spacing、optical font sizing、isolation、interaction condition 和 motion playback 尚未证明。
- logical margin 和 padding 目前只在 LTR fixture 方向中证明。RTL 正确性在单独实现并证明之前仍为 unsupported。
- 除非单个单元条目另有说明，grid track list、\`minmax\`、intrinsic sizing keyword、大多数 keyword 值、token inheritance/unresolved 行为、依赖状态的 \`when\` 条件、role、layer 和 motion 仍为 unsupported。
`;
}

fs.writeFileSync(path.join(repoRoot, "docs/en/render-gpui.md"), en());
fs.writeFileSync(path.join(repoRoot, "docs/ko/render-gpui.md"), ko());
fs.writeFileSync(path.join(repoRoot, "docs/zh-CN/render-gpui.md"), zh());
console.log(`updated GPUI docs: ${supported}/${total} supported`);
