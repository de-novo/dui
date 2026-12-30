> Optional reference only. The default viewer uses GPUI. See the [runtime contract](roadmap.md).

English | [简体中文](../zh-CN/render-web.md) | [한국어](../ko/render-web.md)

# Web render adapter

`adapters/render-web` draws a schema-v1 source model as DOM and CSS for the `web` platform.

`color: inherit` is preserved as a real CSS inheritance declaration when the model has no proven parent colour. The rendered child therefore uses the parent element's used fallback colour rather than a UA override such as a link or button colour; the child remains marked unresolved because the missing parent declaration is still unknown. Proven document `color` declarations initialize that inheritance chain.

## Renderer

The official renderer for this platform column is Google Chrome. The check harness records the exact Chrome version and machine environment in `rules/render/web.json`. Fixtures are captured headlessly at device scale factor 1 in 390×844 and 1440×920 viewports. Chrome is used here because it is the web platform renderer; this path is separate from the #502 comparison path.

Before navigation, every render page pins `prefers-color-scheme` through the Chrome DevTools Protocol. The emulated value is the caller's explicit `colorScheme`, then the document scheme proven by expansion, then the same visible light fallback the renderer records when the document scheme is unproven. A render therefore does not follow the host OS appearance. Geometry comparison renders with the colour scheme recorded for its Chrome reference; when an existing reference does not serialize that input, the measurement harness states the known reference-capture default (light). A box drawn as a renderer placeholder (`.dui-placeholder`) is background-not-comparable with its placeholder reason rather than a background mismatch.

## Proof model

Each generated fixture is validated by `dui-core` through the Rust crate `adapters/render-web/model-validator`. The DOM renderer in `src/browser/` (joined into one page script, `dist/browser.js`, by `src/join-browser.ts`) then renders the model in Chrome. For every viewport the harness captures a PNG through the Chrome DevTools Protocol and compares the adapter output with an independent static HTML reference region. Colour comparisons allow a maximum RGB channel difference of 2; geometry is compared exactly at capture scale. Conditional, role, layer, motion, token, inherited, unresolved-placeholder, length-unit, grid-track, and transform fixtures add the interaction or environment input needed by the cell.

The DOM renderer leaves to Chrome what Chrome draws itself, so that it stays the reference the GPUI renderer is compared with: multi-column containers use Chrome's own columns, breaks, fragmentation and column rules (`nativeColumns`, on by default; `nativeColumns: false` places whole blocks by hand and marks fragmentation unresolved), `wrapShape` becomes `shape-outside`, and the `firstLetter` and `firstLine` generated boxes become `::first-letter` and `::first-line` rules built through the CSS object model. A `dui:before` or `dui:after` box of `display: flex` or `grid` holds its content in one plain block, the anonymous item Chrome makes of a pseudo-element's content list. `imageCrop` is written as `object-view-box`. An image with `imageResolution` gets only a `srcset` with that density descriptor, because a `src` would be another 1x candidate. Web CSS has no content-image cut, so an img with `imageSlice` is drawn as its own border image (`border-image: url(...) <slice> fill / auto / 0 <repeat>`) with the content image moved out of its box; an img with padding, a border or an `imageResolution` other than 1 reports the cut instead, because a border image covers the border box and Chrome reads the slice numbers of an `image-set()` in its natural size. `foregroundLayers` are drawn on an absolutely positioned last child that covers the border box and inherits the box's border widths, padding and corners; a static box becomes `position: relative` for it, and one with an absolutely positioned descendant reports the layers instead, because that would move the descendant. `boxShape` is written as Chrome's own `border-shape`.

The verdicts of `rules/render/web.json` come from another check. `gpui-pictures cells` compares what dui itself draws for a cell with the same reference page in Chrome, at both sizes. Up to 8 pixels may differ by more than 24 in a colour channel. The reference must change when the value is left out, and dui must not report a value that it does not draw. The check also draws six deliberately wrong pictures and fails when it does not see one of them. [`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json) lists the cells that do not pass:

- `failing`: 194 cells are not supported (`picture-check-failed`), each group with its reason and its issue. The check fails when one of them passes.
- `equalityOnly`: 764 cells are equality only. dui's picture equals Chrome's, but the scene shows no effect of the value. They are stored as `unverified` with the reason `equality-only`. They are not a loss, they do not count as supported, and they do not satisfy the release gate. The check fails when one of them shows an effect.
- `provenByTest`: for 25 properties and roles that have only such cells, a named test proves the effect, with its limit. Six have no proof and are unverified: `gridRowSpan`, `fontFeatures`, `fontVariationAxes`, `strokeDashOffset`, `strokeMiterlimit` and `role.list`.

This leaves 4,974 supported cells of 8,941. The check of the DOM renderer runs beside the new one until that renderer is removed ([#2903](https://github.com/de-novo/dui/issues/2903)). It writes no verdict.

A PNG file by itself is not proof. The command of `gpui-pictures cells` is the proof entry point and is recorded per cell in `rules/render/web.json`.

## Commands

```sh
npm --prefix adapters/render-web run generate
npm --prefix adapters/render-web run check:fixtures
npm --prefix adapters/render-web run check
npm --prefix adapters/render-web run check:cell -- style.width=length:px
```

The comparison that writes the verdicts runs from the repository root. Set `DUI_CHROME` to name the browser.

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells --cell style.width=length:px
```

`generate` derives the complete cell list from `schemas/source-model.v1.schema.json` and from what `dui-core` accepts, writes fixtures under `adapters/render-web/fixtures`, and regenerates `rules/render/web.json`. It fails before it writes when a cell of the committed `web.json` is no longer derived, unless the call names it with `--drop <cell>`. `check` validates every fixture, validates the column against `rules/render/schema.json`, verifies that the column has every cell exactly once, renders supported cells in Chrome, and evaluates their pixel assertions. A cell that already has files of its own keeps its model in `fixtures/cells` and its capture spec in `fixtures/specs`. Every other cell is an entry of the cell set of its property family in `fixtures/cell-sets`, for example `style.border.json` for the `style.border*` cells, and its column row names it as `<set file>#<cell>`. `check` fails when a cell is stored in both forms, or when a stored fixture has no column row naming it. Chrome rasterizes a box turned in 3D a little differently at different places on the page, so a cell whose spec sets `capture.stagesInTurn` captures its reference and its baseline in turn at the target's place and compares those pixels.

The Rust crate `model-validator` derives the cells, orders the column and stores the fixtures. It asks the TypeScript scenes (`dist/generate.js`) for the model and capture spec of each cell. Cells that no picture of Chrome proves are listed with their reason in [`unproven-cells.json`](../../adapters/render-web/model-validator/unproven-cells.json); a new one goes there. For some of them the file keeps the CSS declaration that Chrome does not parse. `cargo run --locked -p dui-check --example gpui-pictures -- unparsed` asks Chrome again and fails when it parses one, because the cell can then be proven. The commands `keywords`, `probe` and `validate` answer other tools: `keywords` prints the words of every property and `probe` says what a property accepts.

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

The adapter implements platform semantics itself where the web has no single native API: neutral flex/grid mapping, dot patterns, the five-part shadow fields, `sp` lengths with the fixture font scale, ordered transform operations, `lineSpacing`, layer order, roles, conditional declarations, and motion triggers/easings. Unresolved values are drawn as labelled placeholders. They are proven as placeholders rather than treated as native property support.

Before a capture (`render-model`, its geometry boxes, and `check`), render-web brings stylesheet CSS transitions and finite CSS animations to their end state through Web Animations (`document.getAnimations()`, `finish()` on each `CSSTransition` and `CSSAnimation`), so the capture shows the settled page that Chrome references and the model describe, and identical models measure identically ([#942](https://github.com/de-novo/dui/issues/942)). Stylesheet text is never rewritten. An animation the stylesheet holds paused stays where it is. An infinite CSS animation has no end state: it is held at its start time and reported unresolved with a reason in the `render-model` output and on its geometry box (`styleAnimation`). dui's own motion records are plain Web Animations with fixture-controlled time and are not touched.

Image fitting/declared aspect ratio and hit testing remain outside the cell list pending the maintainer decision recorded in the design notes.
