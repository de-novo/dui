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

const commands = `# Regenerate the per-cell fixtures and assertions.
node adapters/render-gpui/scripts/generate-cell-fixtures.mjs

# Build the standalone fixture crate and validate the models and viewer metadata.
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml
node adapters/render-gpui/scripts/check-fixtures.mjs

# Run every generated proof. Adjust concurrency down on a busy machine.
GPUI_PROOF_CONCURRENCY=4 node adapters/render-gpui/scripts/run-cell-proof.mjs

# Re-run one cell proof exactly.
node adapters/render-gpui/scripts/check-cell.mjs --cell style.width=length:px

# Regenerate and validate the GPUI column.
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs

# For a filtered run, keep existing results for cells outside the filter.
node adapters/render-gpui/scripts/run-cell-proof.mjs --filter style.textShadow=
node adapters/render-gpui/scripts/generate-column.mjs --merge
node adapters/render-gpui/scripts/check-column.mjs

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \\
  --input adapters/render-gpui/fixtures/basic.json \\
  --width 390 --height 844 \\
  --out adapters/render-gpui/target/basic-390x844.png`;

function en() {
  return `# GPUI renderer

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> Status: dui 0.4 G3 experimental implementation. ${supported} of ${total} cells have official-renderer proof; ${unsupported} remain unsupported.
>
> Target role (decided 2026-12-18): this adapter is the starting point for the single GPUI renderer used by the GPUI viewer on desktop and web. The upgrade to GPUI 0.3 and the web build are tracked in [#1494](https://github.com/de-novo/dui/issues/1494).

The GPUI renderer adapter is a standalone Rust crate in [\`adapters/render-gpui/\`](../../adapters/render-gpui/). It reads a schema v1 source model and draws it with GPUI, Zed's official UI framework. The proof path opens a real on-screen GPUI window on macOS, identifies that process-owned window directly, captures the window with macOS \`screencapture\`, converts the PNG to sRGB, and checks exact capture-scale pixel assertions. It is not a reimplementation of GPUI painting and it is not part of the default \`dui\` render path.

## Renderer environment

| Item | Recorded value |
|---|---|
| Renderer | GPUI (\`zed-industries/zed\`, crates.io \`gpui\`) |
| Crate version | \`gpui 0.3.0\` |
| Source revision | \`531fd5df2f7fb9c6f8406f885c5254dfa5755ba9\` |
| OS | macOS 26.5.2 (25F84) |
| SDK / toolchain | Xcode 26.6 (17F113), rustc 1.100.1, cargo 1.100.1 |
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

The \`textShadow\` checks compare solid glyph interiors and clear surroundings with each translated copy in the same capture. They verify signed offsets, colors, layer order and inheritance at zero blur. The \`wordSpacing\` check compares two lines and requires a 24 px shift only after the space.

Only a cell whose fixture passes at both 390×844 and 1440×920 is marked \`supported\`. Passing proof means that the exact window capture has the expected backing dimensions and every assertion sample matches its expected sRGB color with maximum RGB channel difference at most 2. Geometry assertions are probe recipes materialized from the shared \`dui-layout\` box tree exported by the same fixture run; the fixture supplies declared facts such as node identifiers, colors, text, and non-layout paint inputs. Every asserted straight edge is bracketed exactly at the recorded backing scale factor 2: the last inside backing pixel and the first outside backing pixel are adjacent samples. Curved radius assertions solve the elliptical border-edge equation and compare normal-offset inside and outside samples far enough from the antialiased transition to remain exact.

The current proof coverage is intentionally narrow. It covers exact length and clamp resolution for width, height, width/height min/max constraints, logical row/column padding and margins in the LTR fixture direction, flex gaps, simple flex container alignment/distribution/wrapping/growth, solid uniform borders, border radii including percentage radii, opacity, line-height-driven text layout, and one sRGB background-color fixture. Border-width and border-color fixtures declare \`borderStyle: solid\` because those cells test width or color, not absent-style behavior. It does not imply support for shorthand values, intrinsic sizing keywords, RTL writing, grid tracks, transforms, interactions, or motion.

## Layout

| Path | Purpose |
|---|---|
| [\`adapters/render-gpui/Cargo.toml\`](../../adapters/render-gpui/Cargo.toml) | Standalone crate manifest. It has its own empty \`[workspace]\` table and lockfile. |
| [\`adapters/render-gpui/src/main.rs\`](../../adapters/render-gpui/src/main.rs) | Experimental GPUI model viewer. It opens a real window and renders the implemented subset; unsupported nodes and unresolved styles become visible placeholders. |
| [\`adapters/render-gpui/src/bin/validate-fixture.rs\`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | Canonical fixture validator using \`dui-core\` parsing and validation. |
| [\`adapters/render-gpui/fixtures/basic.json\`](../../adapters/render-gpui/fixtures/basic.json) | Schema v1 smoke fixture used by the capture harness. |
| [\`adapters/render-gpui/fixtures/cells/\`](../../adapters/render-gpui/fixtures/cells/) | Generated per-cell source-model fixtures and capture assertions. |
| [\`adapters/render-gpui/scripts/cells.mjs\`](../../adapters/render-gpui/scripts/cells.mjs) | Generates the canonical cell inventory from the merged schema by probing the canonical \`dui-core\` style validator. |
| [\`adapters/render-gpui/scripts/generate-cell-fixtures.mjs\`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | Regenerates the per-cell fixtures and assertions. |
| [\`adapters/render-gpui/scripts/generate-column.mjs\`](../../adapters/render-gpui/scripts/generate-column.mjs) | Regenerates \`rules/render/gpui.json\` from the inventory and proof report. |
| [\`adapters/render-gpui/scripts/check-column.mjs\`](../../adapters/render-gpui/scripts/check-column.mjs) | Validates the column against \`rules/render/schema.json\` and checks for missing, duplicate, or extra cells. |
| [\`adapters/render-gpui/scripts/check-fixtures.mjs\`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | Validates source models with \`dui-core\` and archive metadata with the GPUI viewer parsers. |
| [\`adapters/render-gpui/scripts/capture.mjs\`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver. It requires a built fixture binary and Screen Recording permission. |
| [\`adapters/render-gpui/scripts/window-id.swift\`](../../adapters/render-gpui/scripts/window-id.swift) | CoreGraphics window-list probe used to identify the process-owned on-screen GPUI window. |
| [\`adapters/render-gpui/scripts/check-cell.mjs\`](../../adapters/render-gpui/scripts/check-cell.mjs) | Re-runs one cell proof at both required viewport sizes. |
| [\`adapters/render-gpui/scripts/run-cell-proof.mjs\`](../../adapters/render-gpui/scripts/run-cell-proof.mjs) | Runs all generated cell proofs and writes \`target/cell-proof/report.json\`. |
| [\`adapters/render-gpui/scripts/oracle-assertions.mjs\`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | Materializes compact probe recipes against shared-layout evidence before pixel checking. |
| [\`adapters/render-gpui/scripts/assert-capture.mjs\`](../../adapters/render-gpui/scripts/assert-capture.mjs) | Pixel assertion runner for captured PNGs: exact dimensions and RGB samples/regions with channel tolerance ≤ 2 by default. |
| [\`rules/render/gpui.json\`](../../rules/render/gpui.json) | The GPUI platform column: renderer environment plus all cell results as JSON data. |

## Commands

\`\`\`sh
${commands}
\`\`\`

Proof output files are build artifacts under \`adapters/render-gpui/target/\` and are intentionally not committed. The committed fixtures, assertions, check commands, and column entries are the repeatable proof inputs.

## Shared layout mode

Since the shared-layout rollout ([layout](layout.md) §10) the viewer computes geometry with \`dui-layout\` instead of its own Taffy tree. Text is measured with GPUI's own text system, so the fonts used for measuring and painting agree. The binary paints every box and \`textLines\` fragment at its exact shared-layout coordinates in one canvas pass — no re-layout, re-wrapping or re-alignment — and writes \`--bounds-out\` directly from the box tree. The exported evidence includes resolved border/padding edges and node-relative text fragments so proof probes are materialized from the same geometry the renderer paints. CSS-styled controls paint as CSS boxes; native-looking chrome is limited to controls with no author box styling and a non-\`none\` \`appearance\`. The readiness line reports \`layoutMode\` (\`shared\`, or \`none\` when the model cannot be laid out) and a \`glyphCoverage\` object counting missing \`.notdef\` glyphs across fixed Hangul, CJK and emoji probes plus all measured and painted runs. Shared layout is the only path: the pre-rollout GPUI layout was removed on 2026-12-23. When a model does not parse as schema v1, has no component, or fails in layout, the window states the reason and the report lists it under \`layout\`; the model is not drawn another way. Placeholder strips export no geometry box, matching the web oracle.

\`dui-layout\` change in this rollout (additive, minimal): placeholder nodes are modeled as the canonical height-fixed single-line strip renderers actually paint (\`nowrap\`, one 12px line box plus the 4px vertical insets — 16px total), because the canonical strip's content is absolutely positioned and never wraps.

## Known implementation gaps

- GPUI has a Taffy-backed subset of flexbox and grid layout, but it is not a browser CSS engine. Many CSS-like values in the source model have no direct GPUI API and require exact adapter-level implementation before they can be considered.
- Percentage border widths are unsupported because CSS Backgrounds 3 gives \`<line-width>\` no percentage base and the source model does not define one separately.
- \`fontSize\` and \`color\` glyph cells remain unproven because deterministic glyph-pixel samples require a shared font contract. Line-height geometry proofs do not fill that gap.
- General paint-order transforms, RTL writing direction, independent per-edge border styles, dotted/dashed/double/groove/ridge/inset/outset borders, table display modes, fixed/sticky positioning, backdrop blur, dot-pattern backgrounds, box-shadow parsing, letter spacing, independent line spacing, optical font sizing, isolation, interaction conditions, and motion playback are not proven.
- Logical margins and padding are currently proven only in the LTR fixture direction. RTL correctness remains unsupported until separately implemented and proven.
- Grid track lists, \`minmax\`, intrinsic sizing keywords, most keyword values, token inheritance/unresolved behavior, state-dependent \`when\` conditions, roles, layers, and motion remain unsupported unless their individual cell entries say otherwise.
`;
}

function ko() {
  return `# GPUI 렌더러

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> 상태: dui 0.4 G3 실험 구현. ${total}개 셀 중 ${supported}개에 공식 렌더러 증명이 있고 ${unsupported}개는 아직 unsupported입니다.
>
> 목표 역할(2026-12-18 결정): 이 어댑터는 데스크톱과 웹의 GPUI viewer가 사용하는 단일 GPUI renderer의 출발점입니다. GPUI 0.3 업그레이드와 웹 빌드는 [#1494](https://github.com/de-novo/dui/issues/1494)에서 추적합니다.

GPUI 렌더러 어댑터는 [\`adapters/render-gpui/\`](../../adapters/render-gpui/)의 독립 Rust 크레이트입니다. 스키마 v1 소스 모델을 읽고 Zed의 공식 UI 프레임워크인 GPUI로 그립니다. 증명 경로는 macOS에서 실제 화면에 표시되는 GPUI 창을 열고, 해당 프로세스의 창을 직접 식별하고, macOS \`screencapture\`로 그 창을 캡처한 뒤 PNG를 sRGB로 변환하고 캡처 배율 기준 픽셀 assertion을 검사합니다. GPUI 페인팅을 재구현한 것이 아니며 기본 \`dui\` 렌더 경로에도 포함되지 않습니다.

## 렌더러 환경

| 항목 | 기록 값 |
|---|---|
| 렌더러 | GPUI (\`zed-industries/zed\`, crates.io \`gpui\`) |
| 크레이트 버전 | \`gpui 0.3.0\` |
| 소스 리비전 | \`531fd5df2f7fb9c6f8406f885c5254dfa5755ba9\` |
| OS | macOS 26.5.2 (25F84) |
| SDK / 툴체인 | Xcode 26.6 (17F113), rustc 1.100.1, cargo 1.100.1 |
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

\`textShadow\` 검사는 같은 캡처에서 글자 내부와 주변의 빈 공간을 이동한 그림자와 대조합니다. 흐림이 0일 때 양수·음수 이동 거리, 색, 겹치는 순서와 상속을 확인합니다. \`wordSpacing\` 검사는 두 줄을 비교해 공백 뒤의 글자만 24px 이동하는지 확인합니다.

390×844와 1440×920 두 크기에서 fixture가 모두 통과한 셀만 \`supported\`로 표시합니다. 통과 증명은 exact window capture가 기대 backing 크기를 가지며 모든 assertion sample이 기대 sRGB 색과 RGB 채널 최대 차이 2 이하로 일치함을 뜻합니다. geometry assertion은 같은 fixture 실행이 내보낸 shared \`dui-layout\` box tree에서 구체화되는 probe recipe이며, fixture는 node 식별자, 색상, text, non-layout paint input 같은 선언된 fact만 제공합니다. assertion된 모든 직선 edge는 기록된 backing scale factor 2에서 정확히 bracketing됩니다. 마지막 inside backing pixel과 첫 outside backing pixel이 인접 sample입니다. 곡선 radius assertion은 elliptical border-edge equation을 풀고, antialiased transition 밖에 있는 normal-offset inside/outside sample을 exact color로 비교합니다.

현재 증명 범위는 의도적으로 좁습니다. width, height, width/height min/max constraint, LTR fixture 방향의 logical row/column padding 및 margin, flex gap, 단순 flex container alignment/distribution/wrapping/growth, solid uniform border, percentage radius를 포함한 border radius, opacity, line-height 기반 text layout, sRGB background-color fixture 하나의 length와 clamp 해석을 다룹니다. border-width와 border-color fixture는 absent-style 동작이 아니라 width나 color를 검사하는 셀이므로 \`borderStyle: solid\`를 선언합니다. shorthand, intrinsic sizing keyword, RTL, grid track, transform, interaction, motion 지원을 의미하지 않습니다.

## 구조

| 경로 | 목적 |
|---|---|
| [\`adapters/render-gpui/Cargo.toml\`](../../adapters/render-gpui/Cargo.toml) | 독립 crate manifest. 자체 빈 \`[workspace]\` table과 lockfile이 있습니다. |
| [\`adapters/render-gpui/src/main.rs\`](../../adapters/render-gpui/src/main.rs) | 실험용 GPUI model viewer. 실제 창을 열고 구현된 부분집합을 그리며 unsupported node와 unresolved style은 보이는 placeholder가 됩니다. |
| [\`adapters/render-gpui/src/bin/validate-fixture.rs\`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | \`dui-core\` parsing과 validation을 사용하는 canonical fixture validator입니다. |
| [\`adapters/render-gpui/fixtures/basic.json\`](../../adapters/render-gpui/fixtures/basic.json) | capture harness가 사용하는 schema v1 smoke fixture입니다. |
| [\`adapters/render-gpui/fixtures/cells/\`](../../adapters/render-gpui/fixtures/cells/) | 생성된 per-cell source-model fixture와 capture assertion입니다. |
| [\`adapters/render-gpui/scripts/cells.mjs\`](../../adapters/render-gpui/scripts/cells.mjs) | merged schema를 바탕으로 canonical \`dui-core\` style validator를 probe해 canonical cell inventory를 생성합니다. |
| [\`adapters/render-gpui/scripts/generate-cell-fixtures.mjs\`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | per-cell fixture와 assertion을 다시 생성합니다. |
| [\`adapters/render-gpui/scripts/generate-column.mjs\`](../../adapters/render-gpui/scripts/generate-column.mjs) | inventory와 proof report에서 \`rules/render/gpui.json\`을 다시 생성합니다. |
| [\`adapters/render-gpui/scripts/check-column.mjs\`](../../adapters/render-gpui/scripts/check-column.mjs) | column을 \`rules/render/schema.json\`에 대해 검증하고 누락, 중복, extra cell을 검사합니다. |
| [\`adapters/render-gpui/scripts/check-fixtures.mjs\`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | 소스 모델은 \`dui-core\`로, 아카이브 메타데이터는 GPUI 뷰어의 파서로 검사합니다. |
| [\`adapters/render-gpui/scripts/capture.mjs\`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver. 빌드된 fixture binary와 Screen Recording 권한이 필요합니다. |
| [\`adapters/render-gpui/scripts/window-id.swift\`](../../adapters/render-gpui/scripts/window-id.swift) | 프로세스가 소유한 화면상 GPUI 창을 식별하는 CoreGraphics window-list probe입니다. |
| [\`adapters/render-gpui/scripts/check-cell.mjs\`](../../adapters/render-gpui/scripts/check-cell.mjs) | 하나의 cell proof를 두 필수 viewport 크기에서 다시 실행합니다. |
| [\`adapters/render-gpui/scripts/run-cell-proof.mjs\`](../../adapters/render-gpui/scripts/run-cell-proof.mjs) | 생성된 모든 cell proof를 실행하고 \`target/cell-proof/report.json\`을 씁니다. |
| [\`adapters/render-gpui/scripts/oracle-assertions.mjs\`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | pixel 검사 전에 compact probe recipe를 shared-layout evidence에 대해 구체화합니다. |
| [\`adapters/render-gpui/scripts/assert-capture.mjs\`](../../adapters/render-gpui/scripts/assert-capture.mjs) | 캡처된 PNG의 pixel assertion runner: exact dimension과 기본 channel tolerance ≤ 2의 RGB sample/region을 검사합니다. |
| [\`rules/render/gpui.json\`](../../rules/render/gpui.json) | GPUI platform column: renderer 환경과 모든 cell 결과를 JSON 데이터로 담습니다. |

## 명령

\`\`\`sh
${commands}
\`\`\`

증명 출력은 \`adapters/render-gpui/target/\` 아래의 빌드 산출물이며 커밋하지 않습니다. 커밋된 fixture, assertion, check 명령, column 항목이 반복 가능한 증명 입력입니다.

## shared layout 모드

shared-layout rollout([layout](layout.md) §10) 이후 viewer는 자체 Taffy tree 대신 \`dui-layout\`으로 geometry를 계산합니다. Text는 GPUI 자체 text system으로 측정하므로 measuring과 painting에 사용하는 font가 일치합니다. binary는 모든 box와 \`textLines\` fragment를 한 canvas pass에서 정확한 shared-layout 좌표에 그립니다. re-layout, re-wrapping, re-alignment가 없으며 \`--bounds-out\`은 box tree에서 직접 기록합니다. 내보낸 evidence에는 resolved border/padding edge와 node-relative text fragment가 포함되어 proof probe가 renderer가 그리는 같은 geometry에서 materialize됩니다. CSS-styled control은 CSS box로 그리고, native-looking chrome은 author box styling이 없고 \`appearance\`가 \`none\`이 아닌 control로 제한됩니다. readiness line은 \`layoutMode\`(\`shared\` 또는 \`legacy\`)과 fixed Hangul/CJK/emoji probe 및 모든 measured/painted run에서 누락된 \`.notdef\` glyph 수를 세는 \`glyphCoverage\` object를 보고합니다. \`--layout-mode legacy\`는 before/after evidence를 위해 rollout 이전 경로를 유지하고, shared layout이 실패하면 renderer는 stderr warning과 함께 그 경로로 fallback합니다. Placeholder strip은 legacy recorder 및 web oracle과 마찬가지로 geometry box를 export하지 않습니다.

이 rollout의 \`dui-layout\` 변경(additive, minimal)은 placeholder node를 renderer가 실제로 그리는 canonical height-fixed single-line strip으로 모델링한 것입니다(\`nowrap\`, 12px line box 하나와 4px vertical inset, 총 16px). canonical strip의 content는 absolute positioning되며 wrap되지 않기 때문입니다.

## 알려진 구현 공백

- GPUI는 Taffy 기반 flexbox/grid 일부를 제공하지만 브라우저 CSS 엔진이 아닙니다. 소스 모델의 여러 CSS-like 값은 GPUI API에 직접 대응하지 않으므로 먼저 어댑터 수준에서 정확히 구현해야 합니다.
- percentage border width는 unsupported입니다. CSS Backgrounds 3는 \`<line-width>\`에 percentage 기준을 두지 않으며 source model도 별도 기준을 정의하지 않습니다.
- \`fontSize\`와 \`color\` glyph 셀은 deterministic glyph-pixel sample에 shared font contract가 필요하므로 아직 증명되지 않습니다. line-height geometry 증명이 그 공백을 메우지 않습니다.
- 일반 paint-order transform, RTL writing direction, 독립 per-edge border style, 점선/파선/이중선/groove/ridge/inset/outset border, table display, fixed/sticky positioning, backdrop blur, 점 패턴 배경, box-shadow parsing, letter spacing, 독립 line spacing, optical font sizing, isolation, interaction condition, motion playback은 증명되지 않았습니다.
- logical margin과 padding은 현재 LTR fixture 방향에서만 증명되었습니다. RTL 정확성은 별도로 구현하고 증명하기 전까지 unsupported입니다.
- 개별 셀 항목이 달리 말하지 않는 한 grid track list, \`minmax\`, intrinsic sizing keyword, 대부분의 keyword 값, token inheritance/unresolved 동작, 상태 의존 \`when\` 조건, role, layer, motion은 unsupported입니다.
`;
}

function zh() {
  return `# GPUI 渲染器

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> 状态：dui 0.4 G3 实验实现。${total} 个单元中 ${supported} 个已有官方渲染器证明，${unsupported} 个仍为 unsupported。
>
> 目标角色（2026-12-18 决定）：此适配器是桌面和 Web 的 GPUI viewer 所使用的单一 GPUI renderer 的起点。GPUI 0.3 升级和 Web 构建在 [#1494](https://github.com/de-novo/dui/issues/1494) 中跟踪。

GPUI 渲染器适配器是 [\`adapters/render-gpui/\`](../../adapters/render-gpui/) 中的独立 Rust crate。它读取 schema v1 源模型，并用 Zed 的官方 UI 框架 GPUI 绘制。证明路径在 macOS 上打开真实可见的 GPUI 窗口，直接识别该进程拥有的窗口，用 macOS \`screencapture\` 捕获该窗口，将 PNG 转换为 sRGB，并检查捕获比例下的精确像素断言。它不是 GPUI 绘制的重新实现，也不属于默认 \`dui\` 渲染路径。

## 渲染器环境

| 项目 | 记录值 |
|---|---|
| 渲染器 | GPUI（\`zed-industries/zed\`，crates.io \`gpui\`） |
| crate 版本 | \`gpui 0.3.0\` |
| 源修订 | \`531fd5df2f7fb9c6f8406f885c5254dfa5755ba9\` |
| OS | macOS 26.5.2 (25F84) |
| SDK / 工具链 | Xcode 26.6 (17F113)、rustc 1.100.1、cargo 1.100.1 |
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

\`textShadow\` 检查在同一张截图中比较字形实心区域、周围留白与各平移副本。模糊半径为零时，验证正负偏移、颜色、图层顺序和继承。\`wordSpacing\` 检查对比两行文字，确认只有空格后的字形移动了 24 px。

只有 fixture 在 390×844 和 1440×920 两种尺寸下都通过的单元才标记为 \`supported\`。通过的证明表示 exact window capture 具有预期 backing 尺寸，并且每个 assertion sample 与预期 sRGB 颜色的 RGB 通道最大差值不超过 2。geometry assertion 是从同一次 fixture 运行导出的 shared \`dui-layout\` box tree 具体化的 probe recipe；fixture 只提供 node 标识符、颜色、文本和非布局 paint 输入等已声明事实。每个被断言的直线 edge 在记录的 backing scale factor 2 下精确夹紧：最后一个 inside backing pixel 与第一个 outside backing pixel 是相邻 sample。曲线 radius assertion 会求 elliptical border-edge equation，并比较距离 antialiased transition 足够远的 normal-offset inside/outside sample 的精确颜色。

当前证明范围有意保持狭窄。它覆盖 width、height、width/height min/max constraint、LTR fixture 方向中的 logical row/column padding 和 margin、flex gap、简单 flex container alignment/distribution/wrapping/growth、solid uniform border、包括 percentage radius 在内的 border radius、opacity、line-height 驱动的文本布局，以及一个 sRGB background-color fixture 的 length 与 clamp 解析。border-width 和 border-color fixture 显式声明 \`borderStyle: solid\`，因为这些单元测试的是宽度或颜色，而不是缺失样式时的行为。它不表示支持 shorthand、intrinsic sizing keyword、RTL、grid track、transform、interaction 或 motion。

## 结构

| 路径 | 用途 |
|---|---|
| [\`adapters/render-gpui/Cargo.toml\`](../../adapters/render-gpui/Cargo.toml) | 独立 crate manifest。它有自己的空 \`[workspace]\` table 和 lockfile。 |
| [\`adapters/render-gpui/src/main.rs\`](../../adapters/render-gpui/src/main.rs) | 实验性 GPUI model viewer。它打开真实窗口并渲染已实现子集；unsupported node 和 unresolved style 会成为可见 placeholder。 |
| [\`adapters/render-gpui/src/bin/validate-fixture.rs\`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | 使用 \`dui-core\` parsing 和 validation 的 canonical fixture validator。 |
| [\`adapters/render-gpui/fixtures/basic.json\`](../../adapters/render-gpui/fixtures/basic.json) | capture harness 使用的 schema v1 smoke fixture。 |
| [\`adapters/render-gpui/fixtures/cells/\`](../../adapters/render-gpui/fixtures/cells/) | 生成的 per-cell source-model fixture 和 capture assertion。 |
| [\`adapters/render-gpui/scripts/cells.mjs\`](../../adapters/render-gpui/scripts/cells.mjs) | 基于 merged schema，通过 probe canonical \`dui-core\` style validator 生成 canonical cell inventory。 |
| [\`adapters/render-gpui/scripts/generate-cell-fixtures.mjs\`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | 重新生成 per-cell fixture 和 assertion。 |
| [\`adapters/render-gpui/scripts/generate-column.mjs\`](../../adapters/render-gpui/scripts/generate-column.mjs) | 从 inventory 和 proof report 重新生成 \`rules/render/gpui.json\`。 |
| [\`adapters/render-gpui/scripts/check-column.mjs\`](../../adapters/render-gpui/scripts/check-column.mjs) | 根据 \`rules/render/schema.json\` 验证 column，并检查缺失、重复或额外 cell。 |
| [\`adapters/render-gpui/scripts/check-fixtures.mjs\`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | 使用 \`dui-core\` 验证源模型，使用 GPUI 查看器的解析器验证归档元数据。 |
| [\`adapters/render-gpui/scripts/capture.mjs\`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver。需要已构建的 fixture binary 和 Screen Recording 权限。 |
| [\`adapters/render-gpui/scripts/window-id.swift\`](../../adapters/render-gpui/scripts/window-id.swift) | 用于识别该进程拥有的屏幕上 GPUI 窗口的 CoreGraphics window-list probe。 |
| [\`adapters/render-gpui/scripts/check-cell.mjs\`](../../adapters/render-gpui/scripts/check-cell.mjs) | 在两个必需 viewport 尺寸下重新运行一个 cell proof。 |
| [\`adapters/render-gpui/scripts/run-cell-proof.mjs\`](../../adapters/render-gpui/scripts/run-cell-proof.mjs) | 运行所有生成的 cell proof，并写入 \`target/cell-proof/report.json\`。 |
| [\`adapters/render-gpui/scripts/oracle-assertions.mjs\`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | 在 pixel 检查前，根据 shared-layout evidence 将紧凑 probe recipe 具体化。 |
| [\`adapters/render-gpui/scripts/assert-capture.mjs\`](../../adapters/render-gpui/scripts/assert-capture.mjs) | 已捕获 PNG 的 pixel assertion runner：检查 exact dimension 以及默认 channel tolerance ≤ 2 的 RGB sample/region。 |
| [\`rules/render/gpui.json\`](../../rules/render/gpui.json) | GPUI platform column：以 JSON 数据记录 renderer 环境和全部 cell 结果。 |

## 命令

\`\`\`sh
${commands}
\`\`\`

证明输出文件是 \`adapters/render-gpui/target/\` 下的构建产物，不会提交。已提交的 fixture、断言、check 命令和 column 条目是可重复的证明输入。

## shared layout 模式

自 shared-layout rollout（[layout](layout.md) §10）以来，viewer 使用 \`dui-layout\` 而不是自己的 Taffy tree 计算 geometry。文本用 GPUI 自己的 text system 测量，因此 measuring 和 painting 使用一致的字体。binary 在一次 canvas pass 中把每个 box 和 \`textLines\` fragment 绘制在精确的 shared-layout 坐标上——没有 re-layout、re-wrapping 或 re-alignment——并直接从 box tree 写入 \`--bounds-out\`。导出的 evidence 包含 resolved border/padding edge 和 node-relative text fragment，因此 proof probe 会从 renderer 实际绘制的同一 geometry 具体化。CSS-styled control 按 CSS box 绘制；native-looking chrome 仅限于没有 author box styling 且 \`appearance\` 不是 \`none\` 的 control。readiness line 报告 \`layoutMode\`（\`shared\` 或 \`legacy\`）以及 \`glyphCoverage\` object；后者统计固定 Hangul/CJK/emoji probe 以及所有 measured/painted run 中缺失的 \`.notdef\` glyph。\`--layout-mode legacy\` 为 before/after evidence 保留 rollout 前路径；当 shared layout 失败时，renderer 会输出 stderr warning 并 fallback 到该路径。与 legacy recorder 和 web oracle 一样，placeholder strip 不导出 geometry box。

此 rollout 中的 \`dui-layout\` 变更（additive、minimal）把 placeholder node 建模为 renderer 实际绘制的 canonical height-fixed single-line strip（\`nowrap\`、一个 12px line box 加上 4px vertical inset，总计 16px），因为 canonical strip 的内容使用 absolute positioning 且不会 wrap。

## 已知实现缺口

- GPUI 提供基于 Taffy 的 flexbox/grid 子集，但不是浏览器 CSS 引擎。源模型中的许多 CSS-like 值没有直接的 GPUI API，必须先由适配器精确实现。
- percentage border width 仍为 unsupported，因为 CSS Backgrounds 3 没有为 \`<line-width>\` 定义 percentage 基准，source model 也没有单独定义。
- \`fontSize\` 和 \`color\` glyph 单元仍未证明，因为确定性的 glyph-pixel sample 需要 shared font contract。line-height geometry 证明不能填补这一缺口。
- 一般 paint-order transform、RTL writing direction、独立 per-edge border style、dotted/dashed/double/groove/ridge/inset/outset border、table display、fixed/sticky positioning、backdrop blur、点阵背景、box-shadow parsing、letter spacing、独立 line spacing、optical font sizing、isolation、interaction condition 和 motion playback 尚未证明。
- logical margin 和 padding 目前只在 LTR fixture 方向中证明。RTL 正确性在单独实现并证明之前仍为 unsupported。
- 除非单个单元条目另有说明，grid track list、\`minmax\`、intrinsic sizing keyword、大多数 keyword 值、token inheritance/unresolved 行为、依赖状态的 \`when\` 条件、role、layer 和 motion 仍为 unsupported。
`;
}

fs.writeFileSync(path.join(repoRoot, "docs/en/render-gpui.md"), en());
fs.writeFileSync(path.join(repoRoot, "docs/ko/render-gpui.md"), ko());
fs.writeFileSync(path.join(repoRoot, "docs/zh-CN/render-gpui.md"), zh());
console.log(`updated GPUI docs: ${supported}/${total} supported`);
