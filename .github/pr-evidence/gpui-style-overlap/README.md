# GPUI Style overlap and clipping

The [scene](../../../adapters/render-gpui/tools/draw-models/examples/gpui-style/overlap.rs) uses GPUI 0.3.0 on macOS at 1×. The [native path](../../../adapters/render-gpui/tools/draw-models/examples/gpui-style/native.rs) styles real divs and captures their prepaint bounds and offscreen GPU output. The [model path](../../../adapters/render-gpui/tools/draw-models/examples/gpui-style/model.rs) sends the same resolved fields through the registered native map and passes the resulting v1 tree to `draw-models`. The two paths share the GPU backend. [Build and run the example](../../../docs/en/platform-inventory.md#compare-gpui-style-with-native-gpui) with `--overlap` to reproduce the complete set.

| Viewport | Native | Before | After | Side-by-side controls | Scores |
| --- | --- | --- | --- | --- | --- |
| 390 × 844 | [GPUI](390x844/native/base.png) | [dui](390x844/before/base.png) | [dui](390x844/dui/base.png) | [MP4](390x844/controls.mp4) | [Before](390x844/before/scores.tsv) · [After](390x844/scores.tsv) |
| 1440 × 920 | [GPUI](1440x920/native/base.png) | [dui](1440x920/before/base.png) | [dui](1440x920/dui/base.png) | [MP4](1440x920/controls.mp4) | [Before](1440x920/before/scores.tsv) · [After](1440x920/scores.tsv) |

The clips show the native capture on the left and dui on the right. Each second alternates the base with one removed declaration. In order the controls remove the later sibling’s background, parent opacity, absolute child position, horizontal clipping and the last frame’s border color. These are still captures of discrete styles. Use the PNGs for pixel measurements.

## What distinguishes the cases

1. A child extends under its own frame’s right edge. A later sibling with a negative margin crosses the same edge. GPUI shows the navy border above the child and the orange sibling above the border. On the phone, pixel (217, 61) is navy and (217, 92) is orange. The desktop samples are 525 pixels farther right. The old ordering put the entire 12 × 48 strip of navy over orange.
2. An offset relative child and an absolutely positioned child overlap in a translucent frame. A translucent sibling and an absolute badge follow it. Removing opacity tests the same contents without the opacity stacking context. Removing either absolute position leaves the insets and resolves the GPUI default to `Relative`. The separate default facts in `style.json` retain their own source spans. This checks the producer supplying resolved defaults. Sparse input with no position can still have CSS static positioning.
3. The same oversized child crosses each rounded frame. The first mask spans the full width, the second the full height, the third excludes every painted edge. All are rectangular. Removing border ink on the third keeps the reserved space and lets the child show throughout the outer box.
4. Four constrained flex items exercise maximum and minimum dimensions, zero shrink and a basis wider than the declared width.

## Measurement

Before uses `4565784a3ea90fa366dfba06c82681aab68bd0a3`. After uses `2e668999af141351700a39d3551ac09472d9fdb7`. The source facts, converted models and native captures are identical across the two runs. Each size has a base and 19 single-field removals. The score files cover all of them. The folder keeps the base inputs, bounds, pictures and five control pairs per size.

At both widths the base changed from 6,718 different RGB pixels to zero. The border strip accounted for 576 and the masks for 6,142. Every one of the 40 after comparisons matches exactly in RGB, alpha and prepaint bounds. All removals change pixels on both paths. The position controls for the pin and badge, the maximum size control and the flex shrink control have fractional layout differences before snapping. The page background is opaque, so this does not verify transparent window alpha. The isolated model layer also has a Rust ordering test. GPUI Style has no independent CSS isolation switch in this scene.
