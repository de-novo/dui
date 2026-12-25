# GPUI Style through the native toolkit and dui

This [opt-in check](../../../docs/en/platform-inventory.md#compare-gpui-style-with-native-gpui) uses the [locked GPUI 0.3.0](../../../adapters/render-gpui/tools/draw-models/Cargo.lock) on macOS. It captures real GPU output offscreen, without opening a visible window. It starts with [three groups of divs](../../../adapters/render-gpui/tools/draw-models/examples/gpui-style/scene.rs) in one scene.

- A reversed flex row has unequal border widths, four distinct corner radii and asymmetric padding. The first child has margins. A growing sibling takes the remaining width.
- A reversed column centers the children along its main axis. One child centers itself across it. The horizontal and vertical gaps differ.
- A translucent background and an overlapping child fade per draw. The page supplies an opaque light ground, so the captured alpha is 255 throughout. RGB records the effect of both the source alpha and opacity. This run cannot establish transparent-window behavior.

The [native reference](../../../adapters/render-gpui/tools/draw-models/examples/gpui-style/native.rs) uses GPUI's styled divs, native flex layout, prepaint bounds and screenshot API. No dui model, card, layout or paint code participates in that capture. The [second path](../../../adapters/render-gpui/tools/draw-models/examples/gpui-style/model.rs) uses the same fields, converts each element through the existing `GPUI/Style.*` rules, and sends a v1 model to `draw-models`. The two paths share the underlying GPUI GPU backend. This does not test that backend against a different GPU implementation or parse Rust source code.

## Inputs and measurements

A baseline and 17 individual removals at each of two viewport sizes test 15 fields. The two extra removals exercise both axes of `gap` and both reversed values of `flex_direction`. A removal has to change pixels relative to the baseline on **both** paths. All recorded pictures use one device pixel per logical pixel. Each row of the score files names the corresponding PNG inside the `native` and `dui` folders.

| Viewport | Native | dui | Source | Converted model | Scores |
| --- | --- | --- | --- | --- | --- |
| 390 × 844 | [PNG](390x844/native/base.png) | [PNG](390x844/dui/base.png) | [Fields](390x844/style.json) | [v1](390x844/base.json) | [Before](390x844/before/scores.tsv) · [After](390x844/scores.tsv) |
| 1440 × 920 | [PNG](1440x920/native/base.png) | [PNG](1440x920/dui/base.png) | [Fields](1440x920/style.json) | [v1](1440x920/base.json) | [Before](1440x920/before/scores.tsv) · [After](1440x920/scores.tsv) |

The first run on `e9d0c23d4` found that removing `display: Flex` did nothing in dui. Direction alone still activated flex layout. An absent border color drew black ink. On the baseline, the background stopped partway under the border, changing 76 pixels around the rounded corners at each size, 61 by more than two RGB steps. The renderer also incorrectly reported overlapping per-draw opacity as unresolved.

| Omitted field | Before | After | Native |
| --- | --- | --- | --- |
| Display | [390](390x844/before/omit-reverse-display.png) | [390](390x844/dui/omit-reverse-display.png) | [390](390x844/native/omit-reverse-display.png) |
| Border color | [1440](1440x920/before/omit-reverse-border_color.png) | [1440](1440x920/dui/omit-reverse-border_color.png) | [1440](1440x920/native/omit-reverse-border_color.png) |

The comparator counts each changed pixel once for RGB and independently for alpha. It reports exact counts, counts above two steps, and maximum absolute differences. The two effect columns compare each removal against its own baseline, so the baseline itself has zeroes there.

The intermediate run at `15ca5d391` put the children in the correct positions when display was removed. A remaining 360 pixels identified a separate ordering error. From x=42 through 101 and y=172 through 177 the child covered the six-pixel bottom border. GPUI drew the border above that child. The final model expresses the distinction with `foregroundLayers: border`. The [intermediate picture](390x844/before/block-under-content.png) shows the break in the bottom edge.

When the column direction is removed, two children shrink to fractional widths. The [layout report](390x844/dui/omit-column-flex_direction.png.json) retains both the unrounded boxes and their positions after the ordinary device-pixel snapping step. For instance, the mint box is 161.4315 px wide in layout and 161 px at prepaint, matching [native GPUI](390x844/native/omit-column-flex_direction.json). The test compares native prepaint bounds to dui prepaint bounds exactly. The earlier score files use `boxesChanged` for raw layout differences. The final scores retain them in `layoutChanged` and add `prepaintChanged`.

## Results on macOS

On `22a08f632dae59ded158f89218023d78bb418a9f`, all 36 picture pairs matched exactly in RGB and alpha. All 360 prepaint rectangles matched. There were no unresolved or unrenderable styles or open reports. Each of the 34 removals changed at least 404 pixels in both paths. The test rejects a channel difference above two steps, but the observed maxima were zero.

Reopening the saved PNGs reproduced every channel and effect count. The native PNGs and the two sets of source facts were byte-identical to the first run. The [SHA-256 manifest](sha256.txt) covers the included files for both viewports. This is a static painting test. There is no interaction or animation to record.

## Repeat

The GPUI crate records source revision `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` in its package metadata. Both `gpui` and `gpui_platform` are pinned to 0.3.0 in the drawing tool. From the repository root with the project dependencies installed, run the following on macOS.

```sh
npm run build:native-map
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target --bin draw-models --example gpui-style
adapters/render-gpui/target/debug/examples/gpui-style
```

Output goes to `target/gpui-style`. Native capture must succeed. The tool uses the converter CLI, the normal renderer, and `shasum` to record the digest of the resolved facts. No live application or browser is involved.
