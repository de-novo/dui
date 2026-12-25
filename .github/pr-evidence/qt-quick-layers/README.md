# Qt Quick layers and opacity

The official Qt Quick Metal host matched GPUI for **112 of 112** base and
omission pairs across 21 registered Item inputs. Before the fix 84 pairs
matched. Both runs used the same authored facts, QML and Qt pixels. All
visible, nonempty scene bounds agreed in both variants at both sizes and scales.

| [External host](hosts.txt) | Before | After | Incomplete references after |
| --- | --- | --- | --- |
| Qt Quick Metal | [84/112](metal-before.tsv) | [112/112](metal.tsv) | 0 |
| Qt Quick software | [84/112](software-before.tsv) | [100/112](software.tsv) | 12 at 2× |

The [original software run](../qt-quick-items/README.md) remains available.
Its last panel exposed the protruding child of a half-opaque parent. Metal
also measures the difference at 2×. Pixel counts for that panel follow.

| Size | Scale | Base before | Base after | Omission before and after |
| --- | --- | --- | --- | --- |
| 390×844 | 1× | 2,292 | 0 | 0 |
| 390×844 | 2× | 9,168 | 0 | 0 |
| 1440×920 | 1× | 6,672 | 0 | 0 |
| 1440×920 | 2× | 26,688 | 0 | 0 |

## What the controls distinguish

The v1 model now expresses a group whose source image ends at its local
border box with `opacityCompositing: bounded-group`. The whole picture fades
once. A clip can require a temporary raster while preserving the opacity of
each paint operation. This matters where the child overlaps its parent.
When a transform maps texels exactly onto device pixels, GPUI samples color
once per pixel and still measures clip coverage at four points.

The first sheet reuses the [original QML](../qt-quick-items/390x844-base/scene.qml).
The second sheet adds these panels, read across each row. See the
[small](layers-390x844-base/assignments.tsv) and [large](layers-1440x920-base/assignments.tsv)
assignment tables and the [base](layers-390x844-base/scene.qml) and
[control](layers-390x844-omit/scene.qml) sources.

| Panel | Assignment removed | Context |
| --- | --- | --- |
| 1 | transform list | Scale about a pivot, rotate 90 degrees, then translate |
| 2 | opacity | Overlap and overflow with default clip and layer settings |
| 3 | clip | Half opacity on each paint operation |
| 4 | layer.enabled | Full opacity and explicit clip disabled |
| 5 | layer.enabled | Parent and child both half opaque |
| 6 | layer.enabled | Explicit clip enabled under a 180-degree ancestor rotation |
| 7 | opacity | Layer enabled in both versions |
| 8 | layer.enabled | A half-opaque parent under another half-opaque ancestor |

## Captures

The silent clips show Qt Metal on the left and GPUI on the right.
Each sheet runs through four one-second frames in order. The first shows
the previous GPUI result, then the corrected base, the omission and the
corrected base again. All images are unscaled. The TSVs use the raw PNGs.

| Size | Original sheet | Additional sheet | Clip |
| --- | --- | --- | --- |
| 390×844 | [Qt](390x844-base/qt-1x.png) · [GPUI](390x844-base/gpui-1x.png) | [Qt](layers-390x844-base/qt-1x.png) · [GPUI](layers-390x844-base/gpui-1x.png) | [8 s](390x844.mp4) |
| 1440×920 | [Qt](1440x920-base/qt-1x.png) · [GPUI](1440x920-base/gpui-1x.png) | [Qt](layers-1440x920-base/qt-1x.png) · [GPUI](layers-1440x920-base/gpui-1x.png) | [8 s](1440x920.mp4) |

Each directory also holds 2× images. The matching `-omit` directories hold
the controls. The software scene graph returned nonopaque layer pixels
on an opaque background at 2×. Those comparisons stay unverified and
are marked with dashes. Metal uses a separate render target and reads
the actual RGBA texture through Qt's rendering hardware interface.

## Run locally

From the repository root use the [original prerequisites](../qt-quick-items/README.md#reproduce-from-the-repository-root)
including `QT_PYTHON`. The second command for the reference host requires Metal.
No toolkit is linked into dui.

```sh
npm run build:native-map
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml --example qt_quick
QT_QUICK_REFERENCE=software cargo run --locked --manifest-path adapters/render-gpui/Cargo.toml --example qt_quick -- --check
QT_QUICK_REFERENCE=metal cargo run --locked --manifest-path adapters/render-gpui/Cargo.toml --example qt_quick -- --check
```

The [example](../../../adapters/render-gpui/examples/qt_quick) emits both
inputs from the same assignments, runs the converter and validates the v1
model. It writes to `target/qt-quick` or `target/qt-quick-metal`. The checks
compare the recorded sources, assignments and results only after rendering.
For the before measurements the renderer, model and converter were at
`ebd3f95e5914038bbbf481ce5e11cbae4db49dec` with this expanded example.

A passing comparison requires both variants to agree within two RGB levels
and 0.001 logical pixels. Each side must change on omission, and the two
crossed comparisons must differ. An input must pass every panel testing
it on the selected backend.

The Metal replay on top of `fb15ac9ef` reproduced all 32 PNGs byte for byte.
At each size and scale the original layers sheet had seven opacity advisories
with the assignments and five with them omitted. Accounting for explicit
per-draw opacity left four and zero. The items sheet had one and zero at
that stage. Reporting bounded groups through the CPU raster's support check
cleared the remaining advisories. All 16 GPUI reports were then empty of
unresolved, unrenderable and open entries. The example fails on any such
entry. A bounded layer with unsupported content still reports a refusal,
even at full opacity.

Coverage starts at authored facts. These cases exercise rectangular paint
with the default layer source rectangle. Custom source rectangles, QML
extraction and arbitrary effects remain outside this comparison. The eight
untested registry inputs are `anchors.alignWhenCentered`, `antialiasing`,
`baselineOffset`, `layer.effect`, `layer.mipmap`, `layer.samples`, `layer.smooth`
and `smooth`.
