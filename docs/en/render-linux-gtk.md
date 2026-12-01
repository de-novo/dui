# Linux GTK renderer (dui 0.4)

English | [简体中文](../zh-CN/render-linux-gtk.md) | [한국어](../ko/render-linux-gtk.md)

`adapters/render-gtk` is the dui 0.4 G3 adapter for Linux GTK. It reads a schema-v1 source model and draws it with GTK 4 rendering technology. The adapter is data-driven only: platform support is recorded in [`rules/render/gtk.json](../../rules/render/gtk.json), and shared crates are not changed.

## Renderer environment

| Item | Value |
|---|---|
| Official renderer | GTK 4, rasterized through a `GskCairoRenderer` render node |
| Container image | `debian:trixie-slim` |
| GTK | 4.18.6+ds-2 |
| Cairo | 1.18.4 |
| Pango | 1.56.3 |
| Display | Xvfb inside a local Linux/aarch64 Docker container |
| Scale factor | 1 |
| Fixture font scale | 1.5 |

The host used for the initial implementation was macOS arm64. Because it is not Linux, GTK runs in the pinned local container above. No Boat or remote VM is used.

## Running the check

```sh
python3 adapters/render-gtk/tools/check.py
```

A single cell can be rerun with the exact command stored in the column file, for example:

```sh
python3 adapters/render-gtk/tools/check.py --cell 'style.width=length:px'
```

The check builds the standalone Rust source-model validator when needed, validates every fixture model with `dui-core`, builds the local GTK image when needed, renders each fixture at 390×844 and 1440×920, samples pixels with RGB channel tolerance at most 2, verifies the column inventory, and exits nonzero on any failure. Captures and the last machine-readable result are written under `adapters/render-gtk/.rendered/`, which is not committed.

## Architecture

- `tools/cells.py` derives the complete 1382-cell inventory from the merged schema and probes `dui-core` validation for accepted value kinds. It keeps the three `inherit` cells that the current validator rejects for `tracks`/`transforms`, because the 0.4 cell contract requires them; those cells are reported unsupported rather than hidden.
- `tools/model-validator` is a standalone Rust crate with its own workspace and lock file. It links `dui-core` by path and does not modify shared crates.
- `tools/gtk_renderer.py` implements the adapter's deterministic layout and paint engine, then rasterizes through GTK/GSK in the official Linux environment.
- `tools/generate_fixtures.py` writes schema-valid model JSON files and separate `.assert.json` pixel assertions.
- `tools/gtk_batch.py` renders fixtures and evaluates the assertions inside the container.
- `tools/generate_column.py` writes the platform column.

## Current coverage

The current column reports 429 supported cells out of 1382. The remaining 953 cells are explicitly `unsupported` with reason `not-implemented`; unsupported `unresolved` placeholder cells are not counted as supported by design. The supported set currently covers exact length, clamp, spacing, sizing constraint, background, border-width, border-radius, border-color, display, flex direction, flex alignment, wrapping, order, growth, shrinkage, flex basis, opacity, and foreground color fixtures that pass the automated GTK pixel checks.

This is not yet complete dui 0.4 perfect support. In particular, text layout, grid placement, transforms, motion, roles, `when` conditions, shadows, overflow behavior, table layout, writing direction, isolation, and most keyword/value-kind cells still require implementation and official-renderer proof.
