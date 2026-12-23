#!/usr/bin/env node
// Updates the three renderer docs from the machine-readable GPUI column and the committed
// picture verdicts.

import fs from "node:fs";
import path from "node:path";
import { repoRoot } from "./cells.mjs";
import { readVerdicts } from "./picture-verdicts.mjs";

const column = JSON.parse(fs.readFileSync(path.join(repoRoot, "rules/render/gpui.json"), "utf8"));
const verdicts = readVerdicts();
const total = column.cells.length;
const count = (test) => column.cells.filter(test).length;
const detailed = (reason, start) => (cell) =>
  cell.reason === reason && cell.detail.startsWith(start);
const results = {
  proven: count((cell) => cell.status === "supported" && cell.fixture.startsWith("adapters/render-web/")),
  hostProven: count((cell) => cell.status === "supported" && cell.fixture.startsWith("rules/controls/")),
  differs: count((cell) => cell.reason === "assertion-failed"),
  chrome: count(detailed("no-official-renderer-proof", "Chrome cannot draw")),
  webNotDrawn: count(detailed("no-official-renderer-proof", "the web renderer does not draw")),
  webUnproven: count(detailed("no-official-renderer-proof", "the web renderer's picture")),
  placeholder: count((cell) => cell.reason === "placeholder-only"),
};
const allProven = results.proven + results.hostProven;
const notProven = results.chrome + results.webNotDrawn + results.webUnproven;
if (Object.values(results).reduce((sum, value) => sum + value, 0) !== total)
  throw new Error("a GPUI column row has a result the docs do not name");
const options = verdicts.options.join(" ");

// The properties with the most cells whose pictures differ from Chrome's.
const differing = new Map();
for (const cell of column.cells.filter((entry) => entry.reason === "assertion-failed")) {
  const property = cell.cell.split("=")[0];
  differing.set(property, (differing.get(property) ?? 0) + 1);
}
const differingRows = [...differing.entries()]
  .sort(([a, x], [b, y]) => y - x || a.localeCompare(b))
  .slice(0, 20)
  .map(([property, cells]) => `| \`${property}\` | ${cells} |`)
  .join("\n");

const commands = `# Build the tool that draws models without a window.
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \\
  --target-dir adapters/render-gpui/target

# Compare every cell model with Chrome and record the verdicts.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs ${options} --verdicts

# Compare some models again; the verdicts of the others are kept.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs ${options} --verdicts --filter style.wrapShape

# Record what a platform host's pictures prove of the values Chrome cannot draw
# (a whole run in the host's own look; see compare-platform-pictures.mjs for each host).
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host gtk --proofs

# Regenerate and validate the GPUI column.
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \\
  --input adapters/render-gpui/fixtures/basic.json \\
  --width 390 --height 844 \\
  --out adapters/render-gpui/target/basic-390x844.png`;

function en() {
  return `# GPUI renderer

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> Status: dui 0.4 G3 experimental implementation. ${allProven} of ${total} cells are proven: dui paints ${results.proven} of their models as Chrome does, and ${results.hostProven} as a platform host's toolkit does. ${results.differs} differ from Chrome's pictures. ${notProven} cannot be proven by a picture of Chrome, which says nothing about whether dui draws them, and ${results.placeholder} are unresolved values drawn as placeholders.
>
> Target role (decided 2026-12-18): this adapter is the starting point for the single GPUI renderer used by the GPUI viewer on desktop and web. The upgrade to GPUI 0.3 and the web build are tracked in [#1494](https://github.com/de-novo/dui/issues/1494).

The GPUI renderer adapter is a standalone Rust crate in [\`adapters/render-gpui/\`](../../adapters/render-gpui/). It reads a schema v1 source model and draws it with GPUI, Zed's official UI framework. The proof path draws the model of each cell without a window with the painter the viewer uses (\`tools/draw-models\`), draws the same model in Chrome through the web renderer, and compares the two pictures. It is not a reimplementation of GPUI painting and it is not part of the default \`dui\` render path.

## Renderer environment

| Item | Recorded value |
|---|---|
| Renderer | GPUI (\`zed-industries/zed\`, crates.io \`gpui\`) |
| Crate version | \`gpui 0.3.0\` |
| Source revision | \`531fd5df2f7fb9c6f8406f885c5254dfa5755ba9\` |
| OS | macOS 26.5.2 (25F84), Apple M1 Pro |
| Toolchain | rustc 1.100.1, cargo 1.100.1 |
| Comparison Chrome | ${verdicts.chrome} |
| Comparison options | \`${options}\`, 390×844 pictures |

## Current cell result

The inventory is the one of the web column: **${total} cells**, which [\`adapters/render-web/src/cells.ts\`](../../adapters/render-web/src/cells.ts) derives from the model validator into [\`rules/render/web.json\`](../../rules/render/web.json). [\`rules/render/gpui.json\`](../../rules/render/gpui.json) gives each cell the result of the committed picture verdicts in [\`adapters/render-gpui/fixtures/picture-verdicts.json\`](../../adapters/render-gpui/fixtures/picture-verdicts.json).

| Result | Cells |
|---|---:|
| Proven: dui paints the model as Chrome does | ${results.proven} |
| Proven: Chrome cannot draw the value, and dui paints it as a platform host does | ${results.hostProven} |
| Different from Chrome's picture (\`assertion-failed\`) | ${results.differs} |
| Not proven: Chrome cannot draw the value (\`no-official-renderer-proof\`) | ${results.chrome} |
| Not proven: the web renderer does not draw the value yet (\`no-official-renderer-proof\`) | ${results.webNotDrawn} |
| Not proven: the web renderer's own picture of the value is not proven (\`no-official-renderer-proof\`) | ${results.webUnproven} |
| Unresolved value, drawn as a placeholder (\`placeholder-only\`) | ${results.placeholder} |
| **Total** | **${total}** |

A cell is proven only when the web column proves the web renderer's picture of its model against Chrome's own drawing and dui paints the same model as Chrome paints it through the web renderer. "Not proven" means that no picture of Chrome can prove the cell; it does not mean that dui draws nothing. A value that Chrome cannot draw is proven instead by a picture of a platform host (\`compare-platform-pictures.mjs --proofs\`, recorded in [\`fixtures/platform-verdicts.json\`](../../adapters/render-gpui/fixtures/platform-verdicts.json)): dui's picture must equal the host's, the model must declare the value, and drawing it without the value must change the picture. The detail of each other such cell says what the hosts found, or that no host picture uses it.

Two pictures are equal when at most 8 pixels differ by more than 24 in a colour channel beyond the range of the neighbouring pixels of the other picture, so antialiasing does not count. The \`detail\` of each unsupported row says why in plain words, with what dui reports for the model. \`check-column.mjs\` checks every row against the verdicts without drawing.

## Layout

| Path | Purpose |
|---|---|
| [\`adapters/render-gpui/Cargo.toml\`](../../adapters/render-gpui/Cargo.toml) | Standalone crate manifest. It has its own empty \`[workspace]\` table and lockfile. |
| [\`adapters/render-gpui/src/main.rs\`](../../adapters/render-gpui/src/main.rs) | Experimental GPUI model viewer. It opens a real window and renders the implemented subset; unsupported nodes and unresolved styles become visible placeholders. |
| [\`adapters/render-gpui/src/bin/validate-fixture.rs\`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | Canonical fixture validator using \`dui-core\` parsing and validation. |
| [\`adapters/render-gpui/fixtures/basic.json\`](../../adapters/render-gpui/fixtures/basic.json) | Schema v1 smoke fixture used by the capture harness. |
| [\`adapters/render-gpui/fixtures/cells/\`](../../adapters/render-gpui/fixtures/cells/) | Generated per-cell source-model fixtures and capture assertions. |
| [\`adapters/render-gpui/scripts/cells.mjs\`](../../adapters/render-gpui/scripts/cells.mjs) | Lists the cell inventory: the cell ids of the web column. |
| [\`adapters/render-gpui/scripts/generate-cell-fixtures.mjs\`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | Regenerates the per-cell fixtures and assertions. |
| [\`adapters/render-gpui/scripts/generate-column.mjs\`](../../adapters/render-gpui/scripts/generate-column.mjs) | Regenerates \`rules/render/gpui.json\` from the web column and the picture verdicts. |
| [\`adapters/render-gpui/scripts/column-cells.mjs\`](../../adapters/render-gpui/scripts/column-cells.mjs) | Gives each cell its row: supported, or unsupported with its reason in plain words. |
| [\`adapters/render-gpui/scripts/compare-chrome-pictures.mjs\`](../../adapters/render-gpui/scripts/compare-chrome-pictures.mjs) | Draws each model with dui and with Chrome through the web renderer, compares the pictures, and with \`--verdicts\` records the verdict of each cell model. |
| [\`adapters/render-gpui/fixtures/picture-verdicts.json\`](../../adapters/render-gpui/fixtures/picture-verdicts.json) | The committed verdict of each cell model: the Chrome and the options of the comparison, then one line per picture. |
| [\`adapters/render-gpui/scripts/check-column.mjs\`](../../adapters/render-gpui/scripts/check-column.mjs) | Validates the column against \`rules/render/schema.json\`, the inventory and the picture verdicts, without drawing. |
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

The pictures of a comparison are build artifacts under \`adapters/render-gpui/target/\` and are not committed. The committed verdicts, check commands and column entries are the repeatable proof inputs.

## Shared layout mode

Since the shared-layout rollout ([layout](layout.md) §10) the viewer computes geometry with \`dui-layout\` instead of its own Taffy tree. Text is measured with GPUI's own text system, so the fonts used for measuring and painting agree. The binary paints every box and \`textLines\` fragment at its exact shared-layout coordinates in one canvas pass — no re-layout, re-wrapping or re-alignment — and writes \`--bounds-out\` directly from the box tree. The exported evidence includes resolved border/padding edges and node-relative text fragments so proof probes are materialized from the same geometry the renderer paints. CSS-styled controls paint as CSS boxes; native-looking chrome is limited to controls with no author box styling and a non-\`none\` \`appearance\`. The readiness line reports \`layoutMode\` (\`shared\`, or \`none\` when the model cannot be laid out) and a \`glyphCoverage\` object counting missing \`.notdef\` glyphs across fixed Hangul, CJK and emoji probes plus all measured and painted runs. Shared layout is the only path: the pre-rollout GPUI layout was removed on 2026-12-23. When a model does not parse as schema v1, has no component, or fails in layout, the window states the reason and the report lists it under \`layout\`; the model is not drawn another way. Placeholder strips export no geometry box, matching the web oracle.

\`dui-layout\` change in this rollout (additive, minimal): placeholder nodes are modeled as the canonical height-fixed single-line strip renderers actually paint (\`nowrap\`, one 12px line box plus the 4px vertical insets — 16px total), because the canonical strip's content is absolutely positioned and never wraps.

## Properties that differ most

The properties with the most cells whose pictures differ from Chrome's:

| Property | Cells |
|---|---:|
${differingRows}
`;
}

function ko() {
  return `# GPUI 렌더러

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> 상태: dui 0.4 G3 실험 구현. ${total}개 셀 중 ${allProven}개가 증명되었습니다. dui가 그중 ${results.proven}개의 모델을 Chrome과 같게, ${results.hostProven}개를 플랫폼 호스트의 툴킷과 같게 그립니다. ${results.differs}개는 Chrome 그림과 다릅니다. ${notProven}개는 Chrome의 그림으로 증명할 수 없으며, 이는 dui가 그것을 그리는지와 무관합니다. ${results.placeholder}개는 placeholder로 그리는 미해결 값입니다.
>
> 목표 역할(2026-12-18 결정): 이 어댑터는 데스크톱과 웹의 GPUI viewer가 사용하는 단일 GPUI renderer의 출발점입니다. GPUI 0.3 업그레이드와 웹 빌드는 [#1494](https://github.com/de-novo/dui/issues/1494)에서 추적합니다.

GPUI 렌더러 어댑터는 [\`adapters/render-gpui/\`](../../adapters/render-gpui/)의 독립 Rust 크레이트입니다. 스키마 v1 소스 모델을 읽고 Zed의 공식 UI 프레임워크인 GPUI로 그립니다. 증명 경로는 각 셀의 모델을 뷰어와 같은 painter로 창 없이 그리고(\`tools/draw-models\`), 같은 모델을 웹 렌더러를 거쳐 Chrome으로 그린 뒤 두 그림을 비교합니다. GPUI 페인팅을 재구현한 것이 아니며 기본 \`dui\` 렌더 경로에도 포함되지 않습니다.

## 렌더러 환경

| 항목 | 기록 값 |
|---|---|
| 렌더러 | GPUI (\`zed-industries/zed\`, crates.io \`gpui\`) |
| 크레이트 버전 | \`gpui 0.3.0\` |
| 소스 리비전 | \`531fd5df2f7fb9c6f8406f885c5254dfa5755ba9\` |
| OS | macOS 26.5.2 (25F84), Apple M1 Pro |
| 툴체인 | rustc 1.100.1, cargo 1.100.1 |
| 비교 Chrome | ${verdicts.chrome} |
| 비교 옵션 | \`${options}\`, 390×844 그림 |

## 현재 셀 결과

인벤토리는 웹 column과 같습니다. **${total}개 셀**이며, [\`adapters/render-web/src/cells.ts\`](../../adapters/render-web/src/cells.ts)가 모델 validator에서 [\`rules/render/web.json\`](../../rules/render/web.json)으로 도출합니다. [\`rules/render/gpui.json\`](../../rules/render/gpui.json)은 각 셀에 [\`adapters/render-gpui/fixtures/picture-verdicts.json\`](../../adapters/render-gpui/fixtures/picture-verdicts.json)의 커밋된 그림 판정 결과를 줍니다.

| 결과 | 셀 |
|---|---:|
| 증명됨: dui가 모델을 Chrome과 같게 그립니다 | ${results.proven} |
| 증명됨: Chrome은 이 값을 그릴 수 없고, dui가 플랫폼 호스트와 같게 그립니다 | ${results.hostProven} |
| Chrome 그림과 다름 (\`assertion-failed\`) | ${results.differs} |
| 증명 없음: Chrome이 이 값을 그릴 수 없음 (\`no-official-renderer-proof\`) | ${results.chrome} |
| 증명 없음: 웹 렌더러가 아직 이 값을 그리지 않음 (\`no-official-renderer-proof\`) | ${results.webNotDrawn} |
| 증명 없음: 이 값에 대한 웹 렌더러 자체의 그림이 증명되지 않음 (\`no-official-renderer-proof\`) | ${results.webUnproven} |
| 미해결 값, placeholder로 그림 (\`placeholder-only\`) | ${results.placeholder} |
| **합계** | **${total}** |

웹 column이 그 모델에 대한 웹 렌더러의 그림을 Chrome 자체 그림과 대조해 증명하고, dui가 같은 모델을 Chrome이 웹 렌더러를 거쳐 그리는 것과 같게 그릴 때만 셀이 증명됩니다. "증명 없음"은 Chrome의 어떤 그림도 그 셀을 증명할 수 없다는 뜻이지, dui가 아무것도 그리지 않는다는 뜻이 아닙니다. Chrome이 그릴 수 없는 값은 대신 플랫폼 호스트의 그림으로 증명합니다(\`compare-platform-pictures.mjs --proofs\`, [\`fixtures/platform-verdicts.json\`](../../adapters/render-gpui/fixtures/platform-verdicts.json)에 기록). dui의 그림이 호스트의 그림과 같고, 모델이 그 값을 선언하며, 그 값 없이 그리면 그림이 달라져야 합니다. 그 밖의 셀은 detail에 호스트에서 찾은 것이나 그 값을 쓰는 호스트 그림이 없다는 것을 적습니다.

두 그림은 다른 그림의 이웃 픽셀 범위를 색 채널에서 24보다 더 벗어나는 픽셀이 8개 이하일 때 같습니다. 따라서 안티에일리어싱은 세지 않습니다. unsupported 행마다 \`detail\`이 그 이유와 dui가 모델에 대해 보고한 내용을 쉬운 말로 적습니다. \`check-column.mjs\`는 그리지 않고 모든 행을 판정과 대조합니다.

## 구조

| 경로 | 목적 |
|---|---|
| [\`adapters/render-gpui/Cargo.toml\`](../../adapters/render-gpui/Cargo.toml) | 독립 crate manifest. 자체 빈 \`[workspace]\` table과 lockfile이 있습니다. |
| [\`adapters/render-gpui/src/main.rs\`](../../adapters/render-gpui/src/main.rs) | 실험용 GPUI model viewer. 실제 창을 열고 구현된 부분집합을 그리며 unsupported node와 unresolved style은 보이는 placeholder가 됩니다. |
| [\`adapters/render-gpui/src/bin/validate-fixture.rs\`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | \`dui-core\` parsing과 validation을 사용하는 canonical fixture validator입니다. |
| [\`adapters/render-gpui/fixtures/basic.json\`](../../adapters/render-gpui/fixtures/basic.json) | capture harness가 사용하는 schema v1 smoke fixture입니다. |
| [\`adapters/render-gpui/fixtures/cells/\`](../../adapters/render-gpui/fixtures/cells/) | 생성된 per-cell source-model fixture와 capture assertion입니다. |
| [\`adapters/render-gpui/scripts/cells.mjs\`](../../adapters/render-gpui/scripts/cells.mjs) | 셀 인벤토리를 나열합니다. 웹 column의 셀 id입니다. |
| [\`adapters/render-gpui/scripts/generate-cell-fixtures.mjs\`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | per-cell fixture와 assertion을 다시 생성합니다. |
| [\`adapters/render-gpui/scripts/generate-column.mjs\`](../../adapters/render-gpui/scripts/generate-column.mjs) | 웹 column과 그림 판정에서 \`rules/render/gpui.json\`을 다시 생성합니다. |
| [\`adapters/render-gpui/scripts/column-cells.mjs\`](../../adapters/render-gpui/scripts/column-cells.mjs) | 각 셀의 행을 정합니다. supported이거나, 이유를 쉬운 말로 적은 unsupported입니다. |
| [\`adapters/render-gpui/scripts/compare-chrome-pictures.mjs\`](../../adapters/render-gpui/scripts/compare-chrome-pictures.mjs) | 각 모델을 dui로, 그리고 웹 렌더러를 거쳐 Chrome으로 그려 비교하고, \`--verdicts\`로 셀 모델마다 판정을 기록합니다. |
| [\`adapters/render-gpui/fixtures/picture-verdicts.json\`](../../adapters/render-gpui/fixtures/picture-verdicts.json) | 커밋된 셀 모델별 판정입니다. 비교에 쓴 Chrome과 옵션, 그리고 그림마다 한 줄입니다. |
| [\`adapters/render-gpui/scripts/check-column.mjs\`](../../adapters/render-gpui/scripts/check-column.mjs) | column을 \`rules/render/schema.json\`, 인벤토리, 그림 판정에 대해 그리지 않고 검사합니다. |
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

비교한 그림은 \`adapters/render-gpui/target/\` 아래의 빌드 산출물이며 커밋하지 않습니다. 커밋된 판정, check 명령, column 항목이 반복 가능한 증명 입력입니다.

## shared layout 모드

shared-layout rollout([layout](layout.md) §10) 이후 viewer는 자체 Taffy tree 대신 \`dui-layout\`으로 geometry를 계산합니다. Text는 GPUI 자체 text system으로 측정하므로 measuring과 painting에 사용하는 font가 일치합니다. binary는 모든 box와 \`textLines\` fragment를 한 canvas pass에서 정확한 shared-layout 좌표에 그립니다. re-layout, re-wrapping, re-alignment가 없으며 \`--bounds-out\`은 box tree에서 직접 기록합니다. 내보낸 evidence에는 resolved border/padding edge와 node-relative text fragment가 포함되어 proof probe가 renderer가 그리는 같은 geometry에서 materialize됩니다. CSS-styled control은 CSS box로 그리고, native-looking chrome은 author box styling이 없고 \`appearance\`가 \`none\`이 아닌 control로 제한됩니다. readiness line은 \`layoutMode\`(\`shared\` 또는 \`legacy\`)과 fixed Hangul/CJK/emoji probe 및 모든 measured/painted run에서 누락된 \`.notdef\` glyph 수를 세는 \`glyphCoverage\` object를 보고합니다. \`--layout-mode legacy\`는 before/after evidence를 위해 rollout 이전 경로를 유지하고, shared layout이 실패하면 renderer는 stderr warning과 함께 그 경로로 fallback합니다. Placeholder strip은 legacy recorder 및 web oracle과 마찬가지로 geometry box를 export하지 않습니다.

이 rollout의 \`dui-layout\` 변경(additive, minimal)은 placeholder node를 renderer가 실제로 그리는 canonical height-fixed single-line strip으로 모델링한 것입니다(\`nowrap\`, 12px line box 하나와 4px vertical inset, 총 16px). canonical strip의 content는 absolute positioning되며 wrap되지 않기 때문입니다.

## 가장 많이 다른 속성

그림이 Chrome과 다른 셀이 가장 많은 속성입니다.

| 속성 | 셀 |
|---|---:|
${differingRows}
`;
}

function zh() {
  return `# GPUI 渲染器

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> 状态：dui 0.4 G3 实验实现。${total} 个单元中 ${allProven} 个已证明：其中 ${results.proven} 个 dui 绘制其模型与 Chrome 相同，${results.hostProven} 个与平台宿主的工具包相同。${results.differs} 个与 Chrome 的图片不同。${notProven} 个无法用 Chrome 的图片证明，这与 dui 是否绘制它们无关；${results.placeholder} 个是绘制为占位符的未解析值。
>
> 目标角色（2026-12-18 决定）：此适配器是桌面和 Web 的 GPUI viewer 所使用的单一 GPUI renderer 的起点。GPUI 0.3 升级和 Web 构建在 [#1494](https://github.com/de-novo/dui/issues/1494) 中跟踪。

GPUI 渲染器适配器是 [\`adapters/render-gpui/\`](../../adapters/render-gpui/) 中的独立 Rust crate。它读取 schema v1 源模型，并用 Zed 的官方 UI 框架 GPUI 绘制。证明路径用查看器所用的 painter 在无窗口的情况下绘制每个单元的模型（\`tools/draw-models\`），再经由 Web 渲染器在 Chrome 中绘制同一模型，然后比较两张图片。它不是 GPUI 绘制的重新实现，也不属于默认 \`dui\` 渲染路径。

## 渲染器环境

| 项目 | 记录值 |
|---|---|
| 渲染器 | GPUI（\`zed-industries/zed\`，crates.io \`gpui\`） |
| crate 版本 | \`gpui 0.3.0\` |
| 源修订 | \`531fd5df2f7fb9c6f8406f885c5254dfa5755ba9\` |
| OS | macOS 26.5.2 (25F84)、Apple M1 Pro |
| 工具链 | rustc 1.100.1、cargo 1.100.1 |
| 比较用 Chrome | ${verdicts.chrome} |
| 比较选项 | \`${options}\`，390×844 图片 |

## 当前单元结果

清单与 Web column 相同：**${total} 个单元**，由 [\`adapters/render-web/src/cells.ts\`](../../adapters/render-web/src/cells.ts) 从模型 validator 推导到 [\`rules/render/web.json\`](../../rules/render/web.json)。[\`rules/render/gpui.json\`](../../rules/render/gpui.json) 为每个单元给出 [\`adapters/render-gpui/fixtures/picture-verdicts.json\`](../../adapters/render-gpui/fixtures/picture-verdicts.json) 中已提交图片判定的结果。

| 结果 | 单元 |
|---|---:|
| 已证明：dui 绘制模型与 Chrome 相同 | ${results.proven} |
| 已证明：Chrome 无法绘制该值，dui 绘制它与平台宿主相同 | ${results.hostProven} |
| 与 Chrome 的图片不同（\`assertion-failed\`） | ${results.differs} |
| 未证明：Chrome 无法绘制该值（\`no-official-renderer-proof\`） | ${results.chrome} |
| 未证明：Web 渲染器尚未绘制该值（\`no-official-renderer-proof\`） | ${results.webNotDrawn} |
| 未证明：Web 渲染器自身对该值的图片尚未证明（\`no-official-renderer-proof\`） | ${results.webUnproven} |
| 未解析的值，绘制为占位符（\`placeholder-only\`） | ${results.placeholder} |
| **合计** | **${total}** |

只有当 Web column 已将 Web 渲染器对该模型的图片与 Chrome 自身的绘制对照证明，并且 dui 绘制同一模型与 Chrome 经由 Web 渲染器绘制的相同时，单元才算已证明。“未证明”表示 Chrome 的任何图片都无法证明该单元，并不表示 dui 什么都不画。Chrome 无法绘制的值改由平台宿主的图片证明（\`compare-platform-pictures.mjs --proofs\`，记录在 [\`fixtures/platform-verdicts.json\`](../../adapters/render-gpui/fixtures/platform-verdicts.json)）：dui 的图片必须与宿主的相同，模型必须声明该值，且去掉该值重新绘制时图片必须改变。其余此类单元的 detail 写明宿主的发现，或没有宿主图片使用该值。

当与另一张图片相邻像素范围在某个颜色通道上相差超过 24 的像素不超过 8 个时，两张图片视为相同，因此不计抗锯齿。每个 unsupported 行的 \`detail\` 用通俗的话说明原因以及 dui 对该模型的报告。\`check-column.mjs\` 不绘制，逐行与判定核对。

## 结构

| 路径 | 用途 |
|---|---|
| [\`adapters/render-gpui/Cargo.toml\`](../../adapters/render-gpui/Cargo.toml) | 独立 crate manifest。它有自己的空 \`[workspace]\` table 和 lockfile。 |
| [\`adapters/render-gpui/src/main.rs\`](../../adapters/render-gpui/src/main.rs) | 实验性 GPUI model viewer。它打开真实窗口并渲染已实现子集；unsupported node 和 unresolved style 会成为可见 placeholder。 |
| [\`adapters/render-gpui/src/bin/validate-fixture.rs\`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | 使用 \`dui-core\` parsing 和 validation 的 canonical fixture validator。 |
| [\`adapters/render-gpui/fixtures/basic.json\`](../../adapters/render-gpui/fixtures/basic.json) | capture harness 使用的 schema v1 smoke fixture。 |
| [\`adapters/render-gpui/fixtures/cells/\`](../../adapters/render-gpui/fixtures/cells/) | 生成的 per-cell source-model fixture 和 capture assertion。 |
| [\`adapters/render-gpui/scripts/cells.mjs\`](../../adapters/render-gpui/scripts/cells.mjs) | 列出单元清单，即 Web column 的单元 id。 |
| [\`adapters/render-gpui/scripts/generate-cell-fixtures.mjs\`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | 重新生成 per-cell fixture 和 assertion。 |
| [\`adapters/render-gpui/scripts/generate-column.mjs\`](../../adapters/render-gpui/scripts/generate-column.mjs) | 从 Web column 和图片判定重新生成 \`rules/render/gpui.json\`。 |
| [\`adapters/render-gpui/scripts/column-cells.mjs\`](../../adapters/render-gpui/scripts/column-cells.mjs) | 给出每个单元的行：supported，或附有通俗原因的 unsupported。 |
| [\`adapters/render-gpui/scripts/compare-chrome-pictures.mjs\`](../../adapters/render-gpui/scripts/compare-chrome-pictures.mjs) | 用 dui 以及经由 Web 渲染器的 Chrome 绘制每个模型并比较图片；加 \`--verdicts\` 时记录每个单元模型的判定。 |
| [\`adapters/render-gpui/fixtures/picture-verdicts.json\`](../../adapters/render-gpui/fixtures/picture-verdicts.json) | 已提交的每个单元模型的判定：比较所用的 Chrome 和选项，然后每张图片一行。 |
| [\`adapters/render-gpui/scripts/check-column.mjs\`](../../adapters/render-gpui/scripts/check-column.mjs) | 不绘制，按 \`rules/render/schema.json\`、清单和图片判定检查 column。 |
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

比较的图片是 \`adapters/render-gpui/target/\` 下的构建产物，不会提交。已提交的判定、check 命令和 column 条目是可重复的证明输入。

## shared layout 模式

自 shared-layout rollout（[layout](layout.md) §10）以来，viewer 使用 \`dui-layout\` 而不是自己的 Taffy tree 计算 geometry。文本用 GPUI 自己的 text system 测量，因此 measuring 和 painting 使用一致的字体。binary 在一次 canvas pass 中把每个 box 和 \`textLines\` fragment 绘制在精确的 shared-layout 坐标上——没有 re-layout、re-wrapping 或 re-alignment——并直接从 box tree 写入 \`--bounds-out\`。导出的 evidence 包含 resolved border/padding edge 和 node-relative text fragment，因此 proof probe 会从 renderer 实际绘制的同一 geometry 具体化。CSS-styled control 按 CSS box 绘制；native-looking chrome 仅限于没有 author box styling 且 \`appearance\` 不是 \`none\` 的 control。readiness line 报告 \`layoutMode\`（\`shared\` 或 \`legacy\`）以及 \`glyphCoverage\` object；后者统计固定 Hangul/CJK/emoji probe 以及所有 measured/painted run 中缺失的 \`.notdef\` glyph。\`--layout-mode legacy\` 为 before/after evidence 保留 rollout 前路径；当 shared layout 失败时，renderer 会输出 stderr warning 并 fallback 到该路径。与 legacy recorder 和 web oracle 一样，placeholder strip 不导出 geometry box。

此 rollout 中的 \`dui-layout\` 变更（additive、minimal）把 placeholder node 建模为 renderer 实际绘制的 canonical height-fixed single-line strip（\`nowrap\`、一个 12px line box 加上 4px vertical inset，总计 16px），因为 canonical strip 的内容使用 absolute positioning 且不会 wrap。

## 差异最多的属性

图片与 Chrome 不同的单元最多的属性：

| 属性 | 单元 |
|---|---:|
${differingRows}
`;
}

fs.writeFileSync(path.join(repoRoot, "docs/en/render-gpui.md"), en());
fs.writeFileSync(path.join(repoRoot, "docs/ko/render-gpui.md"), ko());
fs.writeFileSync(path.join(repoRoot, "docs/zh-CN/render-gpui.md"), zh());
console.log(`updated GPUI docs: ${allProven}/${total} proven, ${results.hostProven} by platform hosts`);
