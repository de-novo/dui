# GPUI renderer

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> Status: dui 0.4 G3 experimental implementation. 5745 of 8737 cells are proven: dui paints 5737 of their models as Chrome does, and 8 as a platform host's toolkit does. 0 differ from Chrome's pictures. 2452 cannot be proven by a picture of Chrome, which says nothing about whether dui draws them, and 540 are unresolved values drawn as placeholders.
>
> Target role (decided 2026-12-18): this adapter is the starting point for the single GPUI renderer used by the GPUI viewer on desktop and web. The upgrade to GPUI 0.3 and the web build are tracked in [#1494](https://github.com/de-novo/dui/issues/1494).

The GPUI renderer adapter is a standalone Rust crate in [`adapters/render-gpui/`](../../adapters/render-gpui/). It reads a schema v1 source model and draws it with GPUI, Zed's official UI framework. The proof path draws the model of each cell without a window with the painter the viewer uses (`tools/draw-models`), draws the same model in Chrome through the web renderer, and compares the two pictures. It is not a reimplementation of GPUI painting and it is not part of the default `dui` render path.

## Renderer environment

| Item | Recorded value |
|---|---|
| Renderer | GPUI (`zed-industries/zed`, crates.io `gpui`) |
| Crate version | `gpui 0.3.0` |
| Source revision | `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` |
| OS | macOS 26.5.2 (25F84), Apple M1 Pro |
| Toolchain | rustc 1.100.1, cargo 1.100.1 |
| Comparison Chrome | Google Chrome for Testing 161.0.8219.4 |
| Comparison options | `--line-height 24`, 390×844 pictures |

## Current cell result

The inventory is the one of the web column: **8737 cells**, which [`adapters/render-web/src/cells.ts`](../../adapters/render-web/src/cells.ts) derives from the model validator into [`rules/render/web.json`](../../rules/render/web.json). [`rules/render/gpui.json`](../../rules/render/gpui.json) gives each cell the result of the committed picture verdicts in [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json).

| Result | Cells |
|---|---:|
| Proven: dui paints the model as Chrome does | 5737 |
| Proven: Chrome cannot draw the value, and dui paints it as a platform host does | 8 |
| Different from Chrome's picture (`assertion-failed`) | 0 |
| Not proven: Chrome cannot draw the value (`no-official-renderer-proof`) | 2259 |
| Not proven: the web renderer does not draw the value yet (`no-official-renderer-proof`) | 5 |
| Not proven: the web renderer's own picture of the value is not proven (`no-official-renderer-proof`) | 188 |
| Unresolved value, drawn as a placeholder (`placeholder-only`) | 540 |
| **Total** | **8737** |

A cell is proven only when the web column proves the web renderer's picture of its model against Chrome's own drawing and dui paints the same model as Chrome paints it through the web renderer. "Not proven" means that no picture of Chrome can prove the cell; it does not mean that dui draws nothing. A value that Chrome cannot draw is proven instead by a picture of a platform host (`compare-platform-pictures.mjs --proofs`, recorded in [`fixtures/platform-verdicts.json`](../../adapters/render-gpui/fixtures/platform-verdicts.json)): dui's picture must equal the host's, the model must declare the value, and drawing it without the value must change the picture. The detail of each other such cell says what the hosts found, or that no host picture uses it.

Two pictures are equal when at most 8 pixels differ by more than 24 in a colour channel beyond the range of the neighbouring pixels of the other picture, so antialiasing does not count. The `detail` of each unsupported row says why in plain words, with what dui reports for the model. `check-column.mjs` checks every row against the verdicts without drawing.

## Layout

| Path | Purpose |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | Standalone crate manifest. It has its own empty `[workspace]` table and lockfile. |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | Experimental GPUI model viewer. It opens a real window and renders the implemented subset; unsupported nodes and unresolved styles become visible placeholders. |
| [`adapters/render-gpui/src/bin/validate-fixture.rs`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | Canonical fixture validator using `dui-core` parsing and validation. |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | Schema v1 smoke fixture used by the capture harness. |
| [`adapters/render-gpui/fixtures/cells/`](../../adapters/render-gpui/fixtures/cells/) | Generated per-cell source-model fixtures and capture assertions. |
| [`adapters/render-gpui/scripts/cells.mjs`](../../adapters/render-gpui/scripts/cells.mjs) | Lists the cell inventory: the cell ids of the web column. |
| [`adapters/render-gpui/scripts/generate-cell-fixtures.mjs`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | Regenerates the per-cell fixtures and assertions. |
| [`adapters/render-gpui/scripts/generate-column.mjs`](../../adapters/render-gpui/scripts/generate-column.mjs) | Regenerates `rules/render/gpui.json` from the web column and the picture verdicts. |
| [`adapters/render-gpui/scripts/column-cells.mjs`](../../adapters/render-gpui/scripts/column-cells.mjs) | Gives each cell its row: supported, or unsupported with its reason in plain words. |
| [`adapters/render-gpui/scripts/compare-chrome-pictures.mjs`](../../adapters/render-gpui/scripts/compare-chrome-pictures.mjs) | Draws each model with dui and with Chrome through the web renderer, compares the pictures, and with `--verdicts` records the verdict of each cell model. |
| [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json) | The committed verdict of each cell model: the Chrome and the options of the comparison, then one line per picture. |
| [`adapters/render-gpui/scripts/check-column.mjs`](../../adapters/render-gpui/scripts/check-column.mjs) | Validates the column against `rules/render/schema.json`, the inventory and the picture verdicts, without drawing. |
| [`adapters/render-gpui/scripts/check-fixtures.mjs`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | Validates source models with `dui-core` and archive metadata with the GPUI viewer parsers. |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver. It requires a built fixture binary and Screen Recording permission. |
| [`adapters/render-gpui/scripts/window-id.swift`](../../adapters/render-gpui/scripts/window-id.swift) | CoreGraphics window-list probe used to identify the process-owned on-screen GPUI window. |
| [`adapters/render-gpui/scripts/check-cell.mjs`](../../adapters/render-gpui/scripts/check-cell.mjs) | Re-runs one cell proof at both required viewport sizes. |
| [`adapters/render-gpui/scripts/run-cell-proof.mjs`](../../adapters/render-gpui/scripts/run-cell-proof.mjs) | Runs all generated cell proofs and writes `target/cell-proof/report.json`. |
| [`adapters/render-gpui/scripts/oracle-assertions.mjs`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | Materializes compact probe recipes against shared-layout evidence before pixel checking. |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | Pixel assertion runner for captured PNGs: exact dimensions and RGB samples/regions with channel tolerance ≤ 2 by default. |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | The GPUI platform column: renderer environment plus all cell results as JSON data. |

## Commands

```sh
# Build the tool that draws models without a window.
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target

# Compare every cell model with Chrome and record the verdicts.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs --line-height 24 --verdicts

# Compare some models again; the verdicts of the others are kept.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs --line-height 24 --verdicts --filter style.wrapShape

# Record what a platform host's pictures prove of the values Chrome cannot draw
# (a whole run in the host's own look; see compare-platform-pictures.mjs for each host).
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host gtk --proofs

# Regenerate and validate the GPUI column.
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```

The pictures of a comparison are build artifacts under `adapters/render-gpui/target/` and are not committed. The committed verdicts, check commands and column entries are the repeatable proof inputs.

## Shared layout mode

Since the shared-layout rollout ([layout](layout.md) §10) the viewer computes geometry with `dui-layout` instead of its own Taffy tree. Text is measured with GPUI's own text system, so the fonts used for measuring and painting agree. The binary paints every box and `textLines` fragment at its exact shared-layout coordinates in one canvas pass — no re-layout, re-wrapping or re-alignment — and writes `--bounds-out` directly from the box tree. The exported evidence includes resolved border/padding edges and node-relative text fragments so proof probes are materialized from the same geometry the renderer paints. CSS-styled controls paint as CSS boxes; native-looking chrome is limited to controls with no author box styling and a non-`none` `appearance`. The readiness line reports `layoutMode` (`shared`, or `none` when the model cannot be laid out) and a `glyphCoverage` object counting missing `.notdef` glyphs across fixed Hangul, CJK and emoji probes plus all measured and painted runs. Shared layout is the only path: the pre-rollout GPUI layout was removed on 2026-12-23. When a model does not parse as schema v1, has no component, or fails in layout, the window states the reason and the report lists it under `layout`; the model is not drawn another way. Placeholder strips export no geometry box, matching the web oracle.

`dui-layout` change in this rollout (additive, minimal): placeholder nodes are modeled as the canonical height-fixed single-line strip renderers actually paint (`nowrap`, one 12px line box plus the 4px vertical insets — 16px total), because the canonical strip's content is absolutely positioned and never wraps.

## Properties that differ most

The properties with the most cells whose pictures differ from Chrome's:

| Property | Cells |
|---|---:|

