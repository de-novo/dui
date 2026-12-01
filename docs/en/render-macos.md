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

Build the standalone source-model validator:

```sh
cd adapters/render-macos/validator
cargo build --locked
```

Regenerate derived cell fixtures:

```sh
node adapters/render-macos/scripts/generate-cell-fixtures.mjs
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
- `Sources/DuiMacModel`: schema-v1 decoding, layout, text measurement and paint primitives
- `Sources/DuiSwiftUIRenderer`: SwiftUI primitive drawing
- `Sources/DuiAppKitRenderer`: AppKit primitive drawing
- `fixtures/cells`: schema-v1 fixtures and per-viewport assertions
- `scripts`: deterministic cell derivation and fixture generation
- `tools`: capture checks, PNG utilities and column generation
- `validator`: standalone Rust validator crate using `dui-core`

Build products, capture output, logs and validator build output are intentionally not committed.

## Layout path

Geometry is produced by framework layout APIs rather than the adapter's former shared frame engine. SwiftUI uses `HStack(spacing:)`, `VStack(spacing:)`, `ZStack`, `.frame(width:height:minWidth:maxWidth:minHeight:maxHeight)`, `.padding`, alignment, and `.offset` for relative-position offsets. AppKit uses `NSLayoutConstraint` and anchor relationships on real `NSView` objects, including spacing, padding, margin, size, and relative-offset constants, with layer-backed drawing. Shared adapter code only decodes the model and resolves scalar units such as `rem`, `em`, viewport units, `sp`, percentages, and `clamp` before feeding numbers to those native APIs. The capture host does not invoke `DuiMacModel/Layout.swift`.

No custom adapter frame layout exception is currently claimed for a supported cell. If a future value has no native equivalent, its mapping must name that missing API explicitly or the cell remains unsupported.
