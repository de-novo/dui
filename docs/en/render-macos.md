> Optional reference only. The default viewer uses GPUI. See the [runtime contract](roadmap.md).

# macOS renderer proof

The macOS renderer proof checks how the versioned source model is drawn by the two official native UI frameworks: SwiftUI and AppKit. It is verification tooling, not the default dui drawing path.

## Scope

The proof lives in `adapters/render-macos` and produces two columns:

- `rules/render/macos-swiftui.json`
- `rules/render/macos-appkit.json`

Both columns use the shared cell inventory derived from the source-model schema and validator. Every cell is either `supported` or `unsupported`. A partial implementation is unsupported. Unsupported rows carry a machine-readable reason.

The covered environment inputs are logical viewport size, font scale, color scheme, interaction state, and motion time. The proof viewports are 390×844 and 1440×920 logical points. The fixture font scale is 1.

## Capture method

Each checked cell is rendered in a real, borderless, floating, on-screen `NSWindow`. The capture harness identifies that exact process-owned window and captures it with macOS ScreenCaptureKit through `screencapture -l`. It does not use a browser, simulator, emulator, memory-heavy default path, or an offscreen-only bitmap as proof.

Captures are converted to the sRGB color space before reading pixels. Retina backing scale is explicit: sample coordinates in assertion files are backing pixels. RGB comparisons allow a maximum channel difference of 2. Geometry checks bracket exact backing-pixel edges with adjacent inside and outside samples.

A PNG file by itself is not proof. A cell is supported only when its fixture validates against `dui-core`, its repeat check renders it, and every pixel and geometry assertion passes for both viewports.

## Native rendering boundary

`DuiMacModel` decodes schema-v1 JSON and computes deterministic model layout and paint primitives. `DuiSwiftUIRenderer` and `DuiAppKitRenderer` translate those primitives into native SwiftUI and AppKit drawing. Renderers do not inspect source files or contain source extraction logic.

Values that cannot be represented faithfully remain unresolved or are rendered as labelled placeholders and are not counted as semantic support. Platform capabilities that cannot implement a cell are recorded in the column rather than hidden.

## Commands

Run commands from the repository root.

Build the native capture host:

```sh
cd adapters/render-macos
swift build
```

Pull requests that touch `adapters/render-macos` run `swift test --package-path adapters/render-macos` on a macOS runner ([workflow](../../.github/workflows/render-macos.yml)). The test run builds every product, including `dui-coretext-measurer`, so a compile error in shared sources fails the check.

Build the standalone source-model validator:

```sh
cd adapters/render-macos/validator
cargo build --locked
```

Generate derived cell fixtures from the repository root in a fresh directory. Manifest paths retain their repository-relative names. At `b9e984e8f`, the generator produces 1,133 cases and the recorded manifest lists 743. The 390 additional cases have no new verification or support credit. The command leaves recorded evidence intact.

```sh
out=$(mktemp -d)
cargo run --locked -p dui-check --example macos-cells -- "$out"
```

Validate all fixture models:

```sh
python3 - <<'PY' >/tmp/render-macos-fixtures.args
import json
manifest=json.load(open('adapters/render-macos/fixtures/cells/manifest.json'))
print('\\n'.join(row['fixture'] for row in manifest['cells']))
PY
xargs adapters/render-macos/validator/target/debug/dui-render-macos-model-validator < /tmp/render-macos-fixtures.args
```

Check one cell in SwiftUI:

```sh
python3 adapters/render-macos/tools/check_cells.py --renderer swiftui --cell 'style.width=length:px'
```

Check one cell in AppKit:

```sh
python3 adapters/render-macos/tools/check_cells.py --renderer appkit --cell 'style.width=length:px'
```

Run every generated fixture in one renderer:

```sh
python3 adapters/render-macos/tools/check_cells.py --renderer swiftui
python3 adapters/render-macos/tools/check_cells.py --renderer appkit
```

Run the end-to-end secondary alignment real-capture proof and negative diagnostic suite (native SwiftUI, native AppKit, shared `dui-layout` SwiftUI, and shared `dui-layout` AppKit):

```sh
python3 adapters/render-macos/tools/test_secondary_alignment.py
```

Validate the generated column files against the shared inventory and column contract:

```sh
python3 adapters/render-macos/tools/check_columns.py
```

Regenerate columns:

```sh
python3 adapters/render-macos/tools/generate_column.py --renderer swiftui
python3 adapters/render-macos/tools/generate_column.py --renderer appkit
```

## Repository layout

- `Sources/DuiMacRenderHost`: capture host executable
- `Sources/DuiCoreTextMeasurer`: Core Text JSON-lines measurer executable for `dui layout-boxes --measurer`
- `Sources/DuiMacModel`: schema-v1 decoding, shared-layout painting, text measurement and paint primitives
- `Sources/DuiSwiftUIRenderer`: SwiftUI primitive drawing and shared-layout host
- `Sources/DuiAppKitRenderer`: AppKit primitive drawing
- `fixtures/cells`: schema-v1 fixtures and per-viewport assertions
- `scripts`: deterministic cell derivation and fixture generation
- `tools`: capture checks, PNG utilities and column generation
- `validator`: standalone Rust validator crate using `dui-core`

Build products, capture output, logs and validator build output are intentionally not committed.

## Layout path

Explicit verification captures can use the shared layout tree produced by `dui layout-boxes`. The caller passes the tree path in the capture job as `layoutTree`. In this mode the window content paints every box and every `textLines` fragment at the supplied CSS-pixel coordinates. SwiftUI only hosts an exact-position AppKit canvas; it does not re-wrap, re-align, or re-layout the text. AppKit uses the same canvas implementation directly.

The shared mode measures text with `dui-coretext-measurer`, a JSON-lines Core Text program in the same Swift package. The measurer, the `layout_spike` verification helper, and fragment painting use the same `CoreTextMeasure` implementation for family resolution, optical sizing behavior, weight and italic conversion, kerning, Korean/CJK fallback, emoji fallback, and `line-height: normal` metrics. The fallback segmentation is written from Apple Core Text font-cascade behavior and is shared rather than copied into the verifier.

CSS-styled controls are painted as boxes. Native AppKit chrome is inserted only when the control is a native-capable form element, its effective appearance is `auto` or a native macOS appearance value, and every winning box-impacting declaration came from the user-agent sheet. Author box, border, background, fill, padding or radius declarations keep the control on the CSS-painted path while text paint properties still apply. A closed `select` paints its selected text rather than its child `option` boxes.

When a capture job omits `layoutTree`, the legacy SwiftUI/AppKit native-layout path remains available as the fallback compatibility mode for existing cell fixtures. This mirrors the GTK rollout: existing schema-cell checks continue to exercise the old path unless a caller explicitly supplies shared boxes.

The additive `dui-layout` change for this rollout is SVG child geometry. `circle`, `ellipse`, `line`, `path`, `polygon`, `polyline` and `rect` child boxes are transformed from `viewBox` coordinates into the SVG viewport using the same uniform fit the painter uses. Without those boxes the shared renderer would know the outer SVG rectangle but not the geometry evidence for the shapes inside it. The implementation is additive and does not change text, block, flex, grid or table layout.

Build and use the measurer for one expanded model:

```sh
cd adapters/render-macos
swift build
cd ../..
target/debug/dui layout-boxes expanded.json \
  --component 'component#id' \
  --width 390 --height 844 \
  --measurer "$PWD/adapters/render-macos/.build/debug/dui-coretext-measurer" \
  --tree-out tree.json --out boxes.json
```

`tree.json` is the renderer input; `boxes.json` is the flattened geometry evidence consumed by `cargo run --locked -p dui-check --example chrome-oracle -- geometry --boxes`.

## Secondary alignment

Both `DuiSwiftUIRenderer` and `DuiAppKitRenderer` support `justifyItems` (`start`, `center`, `end`, `stretch`), `justifySelf` (`auto`, `start`, `center`, `end`, `stretch`), `alignSelf` (`auto`, `start`, `center`, `end`, `stretch`), and `alignContent` (`start`, `center`, `end`, `stretch`, `spaceBetween`, `spaceAround`, `spaceEvenly`) across both rendering paths:

- **Shared `dui-layout` path** (`SharedLayoutView` and `SwiftUISharedLayoutView`): paints precomputed `dui-layout` boxes directly without re-laying out, forwards `unresolved` and `unrenderable` secondary alignment records to `DuiDiagnosticStore` / `diagnosticsOutput`, and draws a dashed orange outline (`#d97706`) without altering box geometry.
- **Native SwiftUI path** (`SwiftUINativeModelView`, `DuiFlexLayout`): applies per-cell `justifyItems` / `justifySelf` inline alignment and `alignItems` / `alignSelf` cross-axis placement in grid containers, per-child `alignSelf` cross-axis placement in flex containers, and wrapped-line `alignContent` cross-axis distribution (`start`, `center`, `end`, `stretch`, `spaceBetween`, `spaceAround`, `spaceEvenly`).
- **Native AppKit path** (`AppKitNativeModelView`, `DuiFlexContainerView`): applies `NSGridView` cell `xPlacement` / `yPlacement` and Auto Layout constraints for grid `justifyItems` / `justifySelf` / `alignSelf`, and custom flex cross-axis `alignSelf` and wrapped-line `alignContent` distribution in `DuiFlexContainerView`.

Unsupported values are never guessed or silently approximated:

- `baseline` is recorded as `unsupported` with reason `platform-lacks` in `rules/render/macos-swiftui.json` and `rules/render/macos-appkit.json` and emits an explicit `unrenderable` diagnostic.
- Unknown keywords and non-applicable native containers (such as `justifyItems`/`justifySelf` on non-grid flex/block/overlay containers or `alignContent` on non-flex containers) emit explicit `unrenderable` diagnostics and dashed orange fallback outlines.
- `unresolved` declarations remain `placeholder-only` in the rule columns and emit explicit `unresolved` diagnostics without changing layout geometry.
