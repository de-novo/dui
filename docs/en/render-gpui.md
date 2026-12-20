# GPUI renderer

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> Status: dui 0.4 G3 experimental implementation. 368 of 1983 cells have official-renderer proof; 1615 remain unsupported.
>
> Target role (decided 2026-12-18): this adapter is the starting point for the single GPUI renderer used by the GPUI viewer on desktop and web. The upgrade to GPUI 0.3 and the web build are tracked in [#1494](https://github.com/de-novo/dui/issues/1494).
>
> App boundary (decided 2026-12-20, [#1611](https://github.com/de-novo/dui/issues/1611)): this renderer replaces the HTML approximate renderer and the default captured-PNG cards on every interactive surface (`dui open`, `dui desktop`, `dui.sh/demo/`), painting from the versioned source model at `dui-layout` geometry. Only the static `dui.sh` landing and documentation pages stay HTML. `--capture` PNGs remain optional pixel-verification evidence. See the [roadmap](roadmap.md#gpui-app-boundary).

The GPUI renderer adapter is a standalone Rust crate in [`adapters/render-gpui/`](../../adapters/render-gpui/). It reads a schema v1 source model and draws it with GPUI, Zed's official UI framework. The proof path opens a real on-screen GPUI window on macOS, identifies that process-owned window directly, captures the window with macOS `screencapture`, converts the PNG to sRGB, and checks exact capture-scale pixel assertions. It is not a reimplementation of GPUI painting and it is not part of the default `dui` render path.

## Pages and local archives

The [native and web loaders](../../adapters/render-gpui/src/viewer/load.rs) share model selection. Pass a run directory, `graph.json`, `overview.json`, `report.json` or a model to `--map`. On the web, use `?archive=` for one archive or `?manifest=` for a project list. Directory URLs resolve to `graph.json`. With neither option the viewer probes `./archive/runs.json` and falls back to the bundled showcase if the manifest is unavailable.

A screen can name its own model. The loader tries the declared `expandedModel` first, then `expanded-model.json` beside `source-model.json`, then the original source model. A run graph can also put the expanded filename in a screen’s `sourceModel`. The run’s original model remains the fallback if expansion is missing or invalid. The viewer validates the model before using it and passes each complete screen component to `dui-layout`, including fragment roots. Comparison images have no role in this selection.

With Node 26, the repository dependencies, a built dui CLI, Chromium and Trunk 0.22.2 installed, run the following from the repository root. Omit `SHOWCASE_PROJECTS` for the full catalog.

```sh
rustup target add wasm32-unknown-unknown
SHOWCASE_PROJECTS=dui-site npm run build:pages-demo
npm run verify:pages-demo
cargo run --manifest-path adapters/render-gpui/Cargo.toml --locked --bin dui-render-gpui -- --map site/demo/archive/workspace
```

Trunk writes the single-threaded application to the ignored `site/demo/` directory with relative asset URLs. The [Pages contract](web-viewer.md#github-pages-demo) describes the exported evidence and controls.

### Serve a saved run

A normal Cargo build embeds Canvas and never invokes Trunk. To add the GPUI viewer, build its single-threaded bundle once. From the repository root with the CLI dependencies installed, run the following commands.

```sh
rustup target add wasm32-unknown-unknown
(cd adapters/render-gpui && trunk build --release --locked --cargo-profile release-wasm --public-url ./)
cargo build -p dui --locked
target/debug/dui map adapters/render-gpui/fixtures/workspace --entry App.tsx
DUI_GPUI_WEB_DIR=adapters/render-gpui/target/web target/debug/dui open --no-browser RUN_DIR
```

Replace `RUN_DIR` with the map result’s `output` directory. For a comparison, pass two runs of the same project, newest first. Open the printed URL or run `node adapters/render-gpui/scripts/verify-dui-open.mjs URL` with that URL and Chromium available. Set `DUI_CHROMIUM` to its executable if needed. The check exercises both viewports, the expanded model, screen selection, inspector tabs, review requests and unshared WebAssembly memory. Set `DUI_OPEN_FRAMES` to an existing directory to save the frames.

To package the prebuilt directory in the binary, run `DUI_EMBED_GPUI_WASM=1 cargo build -p dui --locked`. The build reads `adapters/render-gpui/target/web` by default. Set `DUI_GPUI_WEB_DIR` to override it. Relative paths at build time start at the repository root and runtime paths start at the working directory. See [local viewer selection and archive URLs](web-viewer.md#local-viewer).

## Renderer environment

| Item | Recorded value |
|---|---|
| Renderer | GPUI (`zed-industries/zed`, crates.io `gpui`) |
| Crate version | `gpui 0.3.0` |
| Source revision | `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` |
| OS | macOS 26.5.2 (25F84) |
| SDK / toolchain | Xcode 26.6 (17F113), rustc 1.100.1, cargo 1.100.1 |
| GPU / display | Apple M1 Pro, Metal 4, built-in Liquid Retina XDR 3456×2234 Retina, backing scale factor 2.0 |
| Capture viewport inputs | 390×844 and 1440×920 logical pixels |
| Capture backing size | 780×1688 and 2880×1840 pixels at the recorded scale factor |
| Font scale | Fixture input; default 1.0 |

## Current cell result

The complete generated inventory has **1983 cells**. The cell identifiers use the shared Android inventory convention, including `tracks:fr`, `tracks:auto`, `tracks:min-content`, and `tracks:max-content` rather than grouped track keyword cells. [`rules/render/gpui.json`](../../rules/render/gpui.json) currently records **368 supported** and **1615 unsupported** cells.

| Unsupported reason | Count |
|---|---:|
| `no-official-renderer-proof` | 41 |
| `not-implemented` | 1574 |
| **Total unsupported** | **1615** |

Only a cell whose fixture passes at both 390×844 and 1440×920 is marked `supported`. Passing proof means that the exact window capture has the expected backing dimensions and every assertion sample matches its expected sRGB color with maximum RGB channel difference at most 2. Geometry assertions are probe recipes materialized from the shared `dui-layout` box tree exported by the same fixture run; the fixture supplies declared facts such as node identifiers, colors, text, and non-layout paint inputs. Every asserted straight edge is bracketed exactly at the recorded backing scale factor 2: the last inside backing pixel and the first outside backing pixel are adjacent samples. Curved radius assertions solve the elliptical border-edge equation and compare normal-offset inside and outside samples far enough from the antialiased transition to remain exact.

The current proof coverage is intentionally narrow. It covers exact length and clamp resolution for width, height, width/height min/max constraints, logical row/column padding and margins in the LTR fixture direction, flex gaps, simple flex container alignment/distribution/wrapping/growth, solid uniform borders, border radii including percentage radii, opacity, line-height-driven text layout, and one sRGB background-color fixture. Border-width and border-color fixtures declare `borderStyle: solid` because those cells test width or color, not absent-style behavior. It does not imply support for shorthand values, intrinsic sizing keywords, RTL writing, grid tracks, transforms, interactions, or motion.

## Layout

| Path | Purpose |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | Standalone crate manifest. It has its own empty `[workspace]` table and lockfile. |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | Experimental GPUI model viewer (`--input` single-frame capture mode and `--map` interactive multi-project screen map). |
| [`adapters/render-gpui/src/bin/dui-render-gpui-web.rs`](../../adapters/render-gpui/src/bin/dui-render-gpui-web.rs) | Single-threaded GPUI WebAssembly viewer entry point supporting `?manifest=` (`projects.json` / `runs.json`), `?archive=` (`graph.json` / `overview.json` / `source-model.json`), and the built-in multi-project showcase. |
| [`adapters/render-gpui/src/viewer/`](../../adapters/render-gpui/src/viewer/) | Shared GPUI interactive viewer (desktop + WASM): multi-project switcher, declared state/slot/overlay switching, Inspector tabs (`Inspect` / `Diff` / `Comments`), camera/filter/search, and canvas painting from `dui-layout`. |
| [`adapters/render-gpui/evidence/map-viewer.md`](../../adapters/render-gpui/evidence/map-viewer.md) | WebAssembly + native interactive map viewer verification, showcase evidence, and measurements (WebGPU & WebGL2 at 1440×920 and 390×844). |
| [`adapters/render-gpui/src/bin/validate-fixture.rs`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | Canonical fixture validator using `dui-core` parsing and validation. |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | Schema v1 smoke fixture used by the capture harness. |
| [`adapters/render-gpui/fixtures/cells/`](../../adapters/render-gpui/fixtures/cells/) | Generated per-cell source-model fixtures and capture assertions. |
| [`adapters/render-gpui/scripts/cells.mjs`](../../adapters/render-gpui/scripts/cells.mjs) | Generates the canonical cell inventory from the merged schema by probing the canonical `dui-core` style validator. |
| [`adapters/render-gpui/scripts/generate-cell-fixtures.mjs`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | Regenerates the per-cell fixtures and assertions. |
| [`adapters/render-gpui/scripts/generate-column.mjs`](../../adapters/render-gpui/scripts/generate-column.mjs) | Regenerates `rules/render/gpui.json` from the inventory and proof report. |
| [`adapters/render-gpui/scripts/check-column.mjs`](../../adapters/render-gpui/scripts/check-column.mjs) | Validates the column against `rules/render/schema.json` and checks for missing, duplicate, or extra cells. |
| [`adapters/render-gpui/scripts/check-fixtures.mjs`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | Validates every fixture with canonical `dui-core` source-model parsing and validation. |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver. It requires a built fixture binary and Screen Recording permission. |
| [`adapters/render-gpui/scripts/window-id.swift`](../../adapters/render-gpui/scripts/window-id.swift) | CoreGraphics window-list probe used to identify the process-owned on-screen GPUI window. |
| [`adapters/render-gpui/scripts/check-cell.mjs`](../../adapters/render-gpui/scripts/check-cell.mjs) | Re-runs one cell proof at both required viewport sizes. |
| [`adapters/render-gpui/scripts/run-cell-proof.mjs`](../../adapters/render-gpui/scripts/run-cell-proof.mjs) | Runs all generated cell proofs and writes `target/cell-proof/report.json`. |
| [`adapters/render-gpui/scripts/oracle-assertions.mjs`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | Materializes compact probe recipes against shared-layout evidence before pixel checking. |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | Pixel assertion runner for captured PNGs: exact dimensions and RGB samples/regions with channel tolerance ≤ 2 by default. |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | The GPUI platform column: renderer environment plus all cell results as JSON data. |

## Commands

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

Proof output files are build artifacts under `adapters/render-gpui/target/` and are intentionally not committed. The committed fixtures, assertions, check commands, and column entries are the repeatable proof inputs.

## Shared layout mode

Since the shared-layout rollout ([layout](layout.md) §10) the viewer computes geometry with `dui-layout` instead of its own Taffy tree. Text is measured with GPUI's own text system, so the fonts used for measuring and painting agree. The binary paints every box and `textLines` fragment at its exact shared-layout coordinates in one canvas pass — no re-layout, re-wrapping or re-alignment — and writes `--bounds-out` directly from the box tree. The exported evidence includes resolved border/padding edges and node-relative text fragments so proof probes are materialized from the same geometry the renderer paints. CSS-styled controls paint as CSS boxes; native-looking chrome is limited to controls with no author box styling and a non-`none` `appearance`. The readiness line reports `layoutMode` (`shared` or `legacy`) and a `glyphCoverage` object counting missing `.notdef` glyphs across fixed Hangul, CJK and emoji probes plus all measured and painted runs. `--layout-mode legacy` keeps the pre-rollout path for before/after evidence, and the renderer falls back to it with a stderr warning when shared layout fails. Placeholder strips export no geometry box, matching the legacy recorder and the web oracle.

`dui-layout` change in this rollout (additive, minimal): placeholder nodes are modeled as the canonical height-fixed single-line strip renderers actually paint (`nowrap`, one 12px line box plus the 4px vertical insets — 16px total), because the canonical strip's content is absolutely positioned and never wraps.

## Known implementation gaps

- GPUI has a Taffy-backed subset of flexbox and grid layout, but it is not a browser CSS engine. Many CSS-like values in the source model have no direct GPUI API and require exact adapter-level implementation before they can be considered.
- Percentage border widths are unsupported because CSS Backgrounds 3 gives `<line-width>` no percentage base and the source model does not define one separately.
- `fontSize` and `color` glyph cells remain unproven because deterministic glyph-pixel samples require a shared font contract. Line-height geometry proofs do not fill that gap.
- General paint-order transforms, RTL writing direction, independent per-edge border styles, dotted/dashed/double/groove/ridge/inset/outset borders, table display modes, fixed/sticky positioning, backdrop blur, dot-pattern backgrounds, box-shadow parsing, letter spacing, independent line spacing, optical font sizing, isolation, interaction conditions, and motion playback are not proven.
- Logical margins and padding are currently proven only in the LTR fixture direction. RTL correctness remains unsupported until separately implemented and proven.
- Grid track lists, `minmax`, intrinsic sizing keywords, most keyword values, token inheritance/unresolved behavior, state-dependent `when` conditions, roles, layers, and motion remain unsupported unless their individual cell entries say otherwise.
