> Optional reference only. The default viewer uses GPUI. See the [runtime contract](roadmap.md).

English | [简体中文](../zh-CN/render-web.md) | [한국어](../ko/render-web.md)

# Web cells and reference pages

`adapters/render-web` holds the cells of the `web` platform column. Each cell has a model and a reference page in HTML and CSS. dui draws the model, Chrome draws the reference page, and the pictures are compared.

## Renderer

The official renderer for this platform column is Google Chrome. The generator records the exact Chrome version and machine environment in `rules/render/web.json`. Chrome draws the reference pages headlessly at device scale factor 1 in 390×844 and 1440×920 viewports.

## Proof model

Each generated fixture is validated by `dui-core` through the Rust crate `adapters/render-web/model-validator`. Its reference page is written from CSS alone and takes nothing from dui’s renderer. Conditional, role, layer, motion, token, inherited, unresolved-placeholder, length-unit, grid-track and transform fixtures add the interaction or environment input needed by the cell.

The verdicts of `rules/render/web.json` come from `gpui-pictures cells`. It compares what dui itself draws for a cell with the same reference page in Chrome, at both sizes. Up to 8 pixels may differ by more than 24 in a colour channel. The value has to show: without it, both the reference and what dui draws must differ from the reference by more than that. dui must not report a value that it does not draw. The check also draws six deliberately wrong pictures and fails when it does not see one of them. [`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json) lists the cells that do not pass:

- `failing`: 148 cells are not supported (`picture-check-failed`), each group with its reason and its issue. The check fails when one of them passes.
- `cannotShow`: two cells, `role.list` and `role.routeOutlet`, change no pixel by definition. They are supported, and their row says why. Each names a test, and the check fails when the test is gone or when the cell does change a picture.

This leaves 5,583 supported cells of 8,719.

A PNG file by itself is not proof. The command of `gpui-pictures cells` is the proof entry point and is recorded per cell in `rules/render/web.json`.

## Commands

```sh
npm --prefix adapters/render-web run generate
npm --prefix adapters/render-web run check:fixtures
```

The comparison that writes the verdicts runs from the repository root. Set `DUI_CHROME` to name the browser.

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells --cell style.width=length:px
```

`generate` derives the complete cell list from `schemas/source-model.v1.schema.json` and from what `dui-core` accepts, writes fixtures under `adapters/render-web/fixtures`, and regenerates `rules/render/web.json`. It fails before it writes when a cell of the committed `web.json` is no longer derived, unless the call names it with `--drop <cell>`. `check:fixtures` generates them again and fails when a committed file differs. A cell that already has files of its own keeps its model in `fixtures/cells` and its capture spec in `fixtures/specs`. Every other cell is an entry of the cell set of its property family in `fixtures/cell-sets`, for example `style.border.json` for the `style.border*` cells, and its column row names it as `<set file>#<cell>`. The generator fails when a cell is stored in both forms. Chrome rasterizes a box turned in 3D a little differently at different places on the page, so a cell whose spec sets `capture.stagesInTurn` captures its reference and its baseline in turn at the target's place and compares those pixels.

The Rust crate `model-validator` derives the cells, orders the column and stores the fixtures. It asks the TypeScript scenes (`dist/generate.js`) for the model and capture spec of each cell. A value that the shared scenes hide has its scene in Rust, in [`shown/scenes.rs`](../../adapters/render-web/model-validator/src/shown/scenes.rs). There another value stands below the tested one, so that leaving the tested one out changes the picture. Cells that no picture of Chrome proves are listed with their reason in [`unproven-cells.json`](../../adapters/render-web/model-validator/unproven-cells.json); a new one goes there. For some of them the file keeps the CSS declaration that Chrome does not parse. `cargo run --locked -p dui-check --example gpui-pictures -- unparsed` asks Chrome again and fails when it parses one, because the cell can then be proven. The commands `keywords`, `probe` and `validate` answer other tools: `keywords` prints the words of every property and `probe` says what a property accepts.

The crate is intentionally outside the root Cargo workspace and has its own lock file. The TypeScript package also has its own lock file; dependency versions are exact and represented in `dependency-catalog.json`.

## Inheriting a structured value

The `inherit` cells for `filter`, `transform`, `fillLayers`, `maskLayers`, `gridAutoRows`, `gridAutoColumns`, `gridTemplateRows` and `gridTemplateColumns` give the parent a nonempty list. The child has exactly one declaration of the tested property. The Chrome reference uses the parent's literal value on the child. The baseline omits only that declaration.

The [offline comparison](../../tools/check/examples/gpui-pictures/cells/inherit.rs) draws the cell with dui at 390×844 and 1440×920: with `inherit`, with the literal value and without the declaration. The inherited and literal pictures must match exactly. Chrome draws the reference page and the baseline page of the cell. In both, omitting the declaration must change at least 256 pixels by more than 2 in an RGB channel. Between dui and Chrome, each RGBA channel at the same pixel must agree within 2, with the value and without it. The comparison fails when dui reports a value that it did not draw. The scores report the largest channel differences.

Run these commands from the repository root with `DUI_CHROME` set to a Chrome build.

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target --bin draw-models
cargo run --locked --release -p dui-check --example gpui-pictures -- inherit \
  --tool adapters/render-gpui/target/debug/draw-models
```

## Coverage notes

Unresolved values are drawn as labelled placeholders. They are proven as placeholders rather than treated as native property support.

Image fitting/declared aspect ratio and hit testing remain outside the cell list pending the maintainer decision recorded in the design notes.
