# Qt Quick Item comparisons

19 of the 29 registered Qt inputs matched in these examples. The [measurements](measurements.tsv)
cover 20 inputs at 390×844 and 1440×920, each at 1× and 2×. Each row compares a
base panel and its control. 76 of 80 rows passed. All 80 had matching geometry
in both variants.

Read each sheet left to right, then top to bottom. The assignment tables link
panel numbers to the QML lines and the model properties attributed to them.
Each directory also contains the generated QML and the 2× captures.

| Viewport | Assignments | Base | Omit one assignment per panel |
| --- | --- | --- | --- |
| 390×844 | [2 columns](390x844-base/assignments.tsv) | [Qt](390x844-base/qt-1x.png) · [GPUI](390x844-base/gpui-1x.png) | [Qt](390x844-omit/qt-1x.png) · [GPUI](390x844-omit/gpui-1x.png) |
| 1440×920 | [4 columns](1440x920-base/assignments.tsv) | [Qt](1440x920-base/qt-1x.png) · [GPUI](1440x920-base/gpui-1x.png) | [Qt](1440x920-omit/qt-1x.png) · [GPUI](1440x920-omit/gpui-1x.png) |

## Scope

Panels 1–19 verify parent fill, margins and edge overrides, free position, explicit
and implicit sizing, rectangular clipping, half opacity on a leaf, a quarter turn,
uniform scaling, a top-left scale origin, visibility and sibling stacking.
Each result applies to the assignment and context shown.

Panel 20 exercises `layer.enabled` on a half-opaque parent. Its gold child
extends beyond the parent's right and bottom edges. The converter writes
`opacityCompositing`. GPUI reports a group opacity limitation on the sheet.
At 1× Qt clips the layer to the parent's bounds and GPUI paints the protruding
part. The base differs by 2,292 pixels on the small sheet and 6,672 on the
large one. The omission matches on both. At 2× the [Qt software host](host.txt)
returned nonopaque pixels in that panel despite the opaque background.
A dash marks unavailable pixel comparisons. This panel earns no direct credit.

These cases leave `anchors.alignWhenCentered`, `antialiasing`, `baselineOffset`,
`layer.effect`, `layer.mipmap`, `layer.samples`, `layer.smooth`, `smooth` and
the `transform` list untested.

## Reproduce from the repository root

Use the repository's Node and Rust toolchains with the wasm32-unknown-unknown
target and an external Python with PySide6 Essentials (6.12.1 here). Set
`QT_PYTHON` to that interpreter. Qt stays outside the build and the product.

```sh
npm run build:native-map
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml --example qt_quick
cargo run --locked --manifest-path adapters/render-gpui/Cargo.toml --example qt_quick -- --check
```

The [Rust example](../../../adapters/render-gpui/examples/qt_quick) emits literal
QML and native facts from one set of assignments. The external Qt Quick engine
loads only QML and renders offscreen. The existing platform converter consumes
the facts. Solid fills supplied by the fixture make the rectangles visible and
receive no credit. The example checks source attribution, validates the v1
model and sends it to the headless GPUI draw tool. The v1 source document is a
JSON array of the QML lines because v1 has no QML language identifier. This
tests conversion from authored facts onward. It does not test QML extraction.

For each panel, visible nonempty scene bounds must match by item ID within
0.001 logical pixels. Both captures must be opaque and each RGB channel must
agree within two levels throughout the panel. The omission must change both
renders, and both crossed comparisons must differ. Verification requires all
four size and scale combinations.

The run writes fresh sources, facts, models, images and reports under
`target/qt-quick`. Use `--check` to compare the new assignment tables and
measurements with the recorded ones after rendering. A successful check
means the results reproduced, including the known gap. Omit the flag to
measure a new host or inspect a change. No recorded image enters either path.
