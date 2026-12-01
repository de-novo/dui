# GPUI renderer

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> Status: dui 0.4 G3 experimental implementation. No render cell is supported yet because this machine does not have enough free disk space to build the GPUI dependency tree and produce official-renderer pixel proof.

The GPUI renderer adapter is a standalone Rust crate in [`adapters/render-gpui/`](../../adapters/render-gpui/). It reads a schema v1 source model and draws it with GPUI, Zed's official UI framework. The intended proof path is a real GPUI window on macOS using the Metal backend, captured from that window by the platform capture harness. It is not a reimplementation of GPUI painting and it is not part of the default `dui` render path.

## Renderer environment

| Item | Recorded value |
|---|---|
| Renderer | GPUI (`zed-industries/zed`, crates.io `gpui`) |
| Crate version | `gpui 0.2.2` |
| Source revision | `69e2130295c2649963eb639fc70b4f2ee8ea1624` |
| OS | macOS 26.5.2 (25F84) |
| SDK / toolchain | Xcode 26.6 (17F113), rustc 1.93.1, cargo 1.93.1 |
| GPU / display | Apple M1 Pro, Metal 4, built-in Liquid Retina XDR 3456×2234 Retina, backing scale factor 2.0 |
| Capture viewport inputs | 390×844 and 1440×920 logical pixels |
| Font scale | Fixture input; default 1.0 |

## Current cell result

The complete generated inventory has **1,378 cells**. All 1,378 are currently `unsupported` in [`rules/render/gpui.json`](../../rules/render/gpui.json):

| Reason | Count | Meaning here |
|---|---:|---|
| `not-implemented` | 1,041 | The adapter has no implementation path for the value or feature yet. |
| `no-official-renderer-proof` | 337 | The adapter has a nominal implementation path, but it has not been built, rendered, captured, and checked on the official renderer. |
| **Total** | **1,378** | **0 supported** |

The distinction is only an implementation-progress signal. It is not proof. No cell is marked `supported`.

## Layout

| Path | Purpose |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | Standalone crate manifest. It has its own empty `[workspace]` table and lockfile. |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | Experimental GPUI model viewer. It opens a real window and renders a partial subset; unsupported nodes and unresolved styles become visible placeholders. |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | Schema v1 smoke fixture used by the capture harness. |
| [`adapters/render-gpui/scripts/cells.mjs`](../../adapters/render-gpui/scripts/cells.mjs) | Generates the canonical cell inventory from the merged schema and the `accepts` value table. |
| [`adapters/render-gpui/scripts/generate-column.mjs`](../../adapters/render-gpui/scripts/generate-column.mjs) | Regenerates `rules/render/gpui.json`. |
| [`adapters/render-gpui/scripts/check-column.mjs`](../../adapters/render-gpui/scripts/check-column.mjs) | Validates the column against `rules/render/schema.json` and checks for missing, duplicate, or extra cells. |
| [`adapters/render-gpui/scripts/check-fixtures.mjs`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | Validates fixture JSON against `schemas/source-model.v1.schema.json`. |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | Experimental macOS window capture driver. It requires a built fixture binary and Screen Recording permission. |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | Pixel assertion runner for captured PNGs: exact dimensions and RGB samples/regions with channel tolerance ≤ 2 by default. |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | The GPUI platform column: renderer environment plus all cell results as JSON data. |

## Commands

```sh
# Regenerate the GPUI column from the canonical cell inventory.
node adapters/render-gpui/scripts/generate-column.mjs

# Validate the column schema and exact cell inventory.
node adapters/render-gpui/scripts/check-column.mjs

# Validate adapter fixtures against source-model schema v1.
node adapters/render-gpui/scripts/check-fixtures.mjs

# Build the standalone fixture crate. Do not run this when free disk space is low.
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml

# Capture the smoke fixture after a successful build.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```

## Known implementation gaps

- The GPUI crate has a Taffy-backed subset of flexbox and grid layout, but it is not a browser CSS engine. Many CSS-like values in the source model have no direct GPUI API and require exact adapter-level implementation before they can be considered.
- General paint-order transforms, RTL writing direction, logical margins in RTL, independent per-edge border styles, dotted/dashed/double/groove/ridge/inset/outset borders, table display modes, fixed/sticky positioning, backdrop blur, dot-pattern backgrounds, box-shadow parsing, letter spacing, independent line spacing, optical font sizing, isolation, interaction conditions, and motion playback are not proven.
- The capture driver uses a fixed macOS screen region. It must be replaced or tightened with exact window identification before pixel assertions can count as proof.
- This worktree had only about 3.8 GiB free disk when the adapter was written. The repository instruction is to stop rather than fill a disk with less than about 20 GB free, so the large GPUI build and real capture were not run here.
