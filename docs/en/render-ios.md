> Optional reference only. The default viewer uses GPUI. See the [runtime contract](roadmap.md).

# iOS render adapter

The iOS render adapter is the explicit pixel-verification adapter for source model schema v1. It is not part of the default `dui map` or `dui open` path. It builds a small SwiftUI host, renders fixtures through UIKit/Core Graphics on an iPhone Simulator, captures official platform output with `xcrun simctl io screenshot`, and evaluates pixel assertions.

## Architecture

The adapter lives in `adapters/render-ios/`:

- `app/` — the SwiftUI/UIKit host. It decodes the versioned source model, computes conditional and inherited styles, lays out boxes, draws them, and exposes file-based fixture playback inside the Simulator container.
- `tools/generate_fixtures.py` — derives the cell list and writes schema-valid source-model fixtures and deterministic assertions.
- `tools/check.py` — broad exploratory capture harness for all fixtures.
- `tools/prove.py` — strict repeatable proof for cells marked `supported`.
- `tools/test_secondary_alignment.py` — simulator integration tests for all 21 supported secondary alignment values on both the shared `dui-layout` and native SwiftUI paths plus negative tests for `baseline`, unknown keywords, and `unresolved` markers.
- `tools/generate_rules.py` and `tools/validate_rules.py` — generate and check the platform column.
- `proof-report.json` — small committed proof report with pass/fail results and PNG SHA-256 digests. Large PNGs remain ignored build output.
- `validator/` — Rust validation/derivation helper that delegates semantic validation to `dui-core`.

The renderer reads only the versioned model. It does not contain extractor or business logic.

## Coverage and current status

The matrix in `rules/render/ios.json` currently contains **1,614** schema-v1 cells. The current truth table is deliberately conservative:

- **24** cells are `supported` because they pass the locked strict proof (`style.width=length:px`, `style.height=length:px`, `style.background=color`, plus the 21 secondary alignment cells: `justifyItems` `start`/`center`/`end`/`stretch`, `justifySelf` `auto`/`start`/`center`/`end`/`stretch`, `alignSelf` `auto`/`start`/`center`/`end`/`stretch`, and `alignContent` `start`/`center`/`end`/`stretch`/`spaceBetween`/`spaceAround`/`spaceEvenly`).
- **1,590** cells are `unsupported`.
- Unsupported reasons are explicit: 1,153 `not-implemented`, 248 `partial`, 94 `placeholder-only`, 91 `assertion-failed`, and 4 `platform-lacks` (inline/cross/line `baseline` alignment across `justifyItems`, `justifySelf`, `alignSelf`, and `alignContent`).

Partial support is not support. Approximate, lossy, and failed exploratory cells are therefore `unsupported` in `rules/render/ios.json`.

## Schema v1 painting inputs

Beyond the conservative cell matrix, the renderer consumes these additive schema-v1 painting inputs directly from the expanded model:

- intrinsic SVG documents are measured from their intrinsic dimensions and drawn through a bounded Core Graphics SVG subset (`svg`, `g`, `path`, `circle`, `ellipse`, `line`, `polygon`, `polyline`, and `rect`), accepting camel-case or hyphenated scalar attribute spellings; unsupported SVG features are render issues rather than silent output;
- placeholders draw their additive `subject` as a single ellipsized line with a scheme-aware light/dark palette, while the full reason remains diagnostic text rather than display content;
- `fillLayers` paints ordered solid, linear-gradient, and radial-gradient layers in Core Graphics, including ordinary explicit/auto sizing, alignment/offset positioning, `repeat`/`noRepeat` tiling, and border/padding/content origin-clip boxes where representable. Conic gradients, repeating gradients, image fills/resource loading, and `space`/`round` repeat modes are left unrendered and reported with the unsupported-property marker.

## Layout path

The explicit expanded-model capture harness has two modes. A job without `layoutTree` keeps the legacy native-layout path: the adapter resolves schema units to numbers, then feeds those numbers into SwiftUI `.frame`, `.padding`, `HStack`/`VStack` spacing and alignment, `Grid`, `.offset`, and `.zIndex` (plus `DuiFlexLayout` for wrapping, proportional flex, `alignSelf`, and `alignContent`). The three native geometry/color proof cells use `.frame(width:)`, `.frame(height:)`, `.background(Color)`, and `.offset` for absolute fixture placement. Broad exploratory rendering also uses those native primitives; unsupported alignment keywords (`baseline` and unknown keywords), non-applicable native containers, and `unresolved` declarations emit explicit `RenderIssue` diagnostics and orange fallback outlines rather than silent approximations.

A job with `layoutTree` is the shared-layout verification path. `dui layout-boxes` computes the tree outside the simulator (with Taffy handling flex/grid geometry including the 21 supported `justifyItems`, `justifySelf`, `alignSelf`, and `alignContent` values, and `adapters/render-macos/.build/debug/dui-coretext-measurer` as the JSON-lines measurer where text measurement is needed). The 21 secondary alignment proof cells run on this path so `IOSSharedLayoutView` paints the precomputed boxes directly without re-laying out, while `baseline`, unknown keywords, and `unresolved` values remain explicitly diagnosed as `unrenderable` / `unresolved` issues. The iOS host compiles the same Apple `CoreTextMeasure.swift` implementation and the same shared-layout schema types as the macOS verification renderer rather than forking them into a UIKit copy. It paints each supplied box and each `textLines` fragment at the supplied coordinates; it does not re-layout, re-wrap, or re-align CSS boxes or text fragments. CSS-styled controls are painted as CSS boxes. Native UIKit chrome is used only for controls proven unstyled with `appearance: auto` (or a platform-native appearance keyword). This remains explicit simulator verification, never the default `dui map` or `dui open` path.

iOS and macOS share Core Text font resolution and fallback, but not the exact font environment: the simulator uses UIKit system fonts while macOS uses AppKit system fonts, and platform font versions can differ. The shared implementation therefore does not claim cross-platform pixel equality. The glyph probe records the iOS measurements beside the macOS measurer output in the PR evidence instead of hiding that difference.

`python3 adapters/render-ios/tools/test_glyph_coverage.py` is the simulator glyph-coverage proof. It measures and paints `한국어 中文 😀` with an intentionally missing first family and requires zero missing glyphs in both operations plus visible non-background glyph pixels.

`python3 adapters/render-ios/tools/test_secondary_alignment.py` verifies all 21 supported secondary alignment values on both the shared `dui-layout` and native SwiftUI paths, the `place-items: center` grid card centering pattern, and 12 negative cases (`baseline`, unknown keywords, and `unresolved` declarations).

## Locked proof metric

A supported cell must pass on a real iPhone Simulator at both logical viewport inputs, 390×844 and 1440×920. Proof assertions use exact interior rectangle geometry, immediate exterior absence probes, and RGB channel tolerance at most 2. Captures are official Simulator screenshots at 1206×2622 pixels and device scale factor 3. Each supported cell has this repeatable command:

```sh
python3 adapters/render-ios/tools/prove.py --cell <cell-id>
```

Run all currently supported proof cells with:

```sh
python3 adapters/render-ios/tools/prove.py
```

The broader exploratory matrix can still be rerun with:

```sh
python3 adapters/render-ios/tools/generate_fixtures.py
python3 adapters/render-ios/tools/check.py --output adapters/render-ios/build/captures
```

`DUI_RENDER_IOS_UDID` may name an existing bootable Simulator. Build output stays under `adapters/render-ios/build/` and is ignored.

## CI proposal

No workflow is committed in this change. A future CI job can run fixture validation, `tools/prove.py`, and the broad capture matrix on a macOS runner, then upload PNG evidence as an artifact. That proposal is described in the PR rather than added under `.github/` here.
