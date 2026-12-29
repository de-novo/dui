# Flutter paint layers in GPUI

Flutter's [Paint.blendMode](https://api.flutter.dev/flutter/dart-ui/Paint/blendMode.html) can apply to a shape or to a saved layer. This comparison uses [Canvas.saveLayer](https://api.flutter.dev/flutter/dart-ui/Canvas/saveLayer.html). Flutter composites the saved children together when the layer is restored. The [host](../../../scripts/platforms/flutter-host/test/layer_blend_test.dart) passes the same paint to the canvas and reads its public getter for the `Flutter/dart:ui.Paint.blendMode` input. The [mapper](../../../rules/input/native.v1.json) supplies the v1 `blendMode` declaration. No drawing command, image tint or foreground paint supplies that declaration.

## Reading the pictures

The phone has three columns and the desktop five. In row order, the first two cells omit the mode and explicitly set `srcOver`. The remaining cells use `clear`, `src`, `dst`, `srcIn`, `dstIn`, `srcOut`, `dstOut`, `srcATop`, `dstATop`, `dstOver`, `xor`, `plus` and `modulate`.

| Viewport | Flutter | GPUI before | GPUI after | Flutter and GPUI | Measurements |
| --- | --- | --- | --- | --- | --- |
| 390 × 844 | [1×](390x844/native/modes-1.png) · [2×](390x844/native/modes-2.png) | [1×](390x844/before/modes-1.png) | [1×](390x844/dui/modes-1.png) · [2×](390x844/dui/modes-2.png) | [Control clip](390x844/controls.mp4) | [Per cell](390x844/scores.tsv) · [Whole window](390x844/history.tsv) |
| 1440 × 920 | [1×](1440x920/native/modes-1.png) · [2×](1440x920/native/modes-2.png) | [1×](1440x920/before/modes-1.png) | [1×](1440x920/dui/modes-1.png) · [2×](1440x920/dui/modes-2.png) | [Control clip](1440x920/controls.mp4) | [Per cell](1440x920/scores.tsv) · [Whole window](1440x920/history.tsv) |

Each cell has a parent at 80% opacity over cream paper. Within that isolated parent the blue and translucent green siblings form the destination. Orange and translucent pink overlap on the source layer. Transparent parts of the source must participate in operations such as `src` and `dstIn`. The host clips explicitly before saving because a layer's bounds alone need not clip. The pink shape extends beyond both sides of the layer and the layer crosses the right edge of the parent. The dark bar is a later positioned sibling. Its color and shape must survive. The source thus tests overlap, both hard clips, untouched siblings and transparent pixels on either side of the operation.

The clips show Flutter on the left and GPUI on the right. Each frame is a separate capture. They show the scene without the source, with the mode omitted, with explicit source-over, with each named mode, with an alternate mode, with the original modes again and finally without the source. The alternate is XOR except in the XOR cell, where it is source. The `dst` result must match removal of the whole source, while assigning source-over instead must visibly change it. The default and explicit source-over controls must match each other. No animation timing is inferred.

## Results

Flutter 3.50.4 (framework `fd84ba6db8`) supplied 20 full-window references. Both viewports ran at 1× and 2× with five scenes each. GPUI at `a43abc760` matched all 1,960 measured rectangles and reported no open, unresolved or unrenderable items. Across all 300 cell comparisons the largest RGB channel difference was two levels out of 255. The pictures are not byte-identical. Final alpha matched everywhere. The cream background makes the final image opaque, so this verifies intermediate transparency by its effect on visible colors. The Rust tests also check the premultiplied channels of transparent outputs directly.

The baseline at `4d3e3185a` used the same ten model files as the candidate. For each original scene it reported 12 unknown layer operators and one enclosing opacity diagnostic. The candidate drew all 12. The existing `plus` cell and both source-over cells were pixel-identical to the baseline. The 12 full-window PNGs for the omitted, explicit source-over and removed-source controls were byte-identical between builds.

| Named modes scene | Pixels with any RGB difference before | After | Pixels with a channel off by more than two before | After |
| --- | ---: | ---: | ---: | ---: |
| 390 × 844 at 1× | 167,366 | 129,716 | 82,462 | 0 |
| 390 × 844 at 2× | 669,464 | 518,864 | 329,848 | 0 |
| 1440 × 920 at 1× | 799,578 | 621,019 | 391,953 | 0 |
| 1440 × 920 at 2× | 3,198,312 | 2,484,076 | 1,567,812 | 0 |

All 13 named operators produced distinct pictures in each of the four configurations. Omitting the mode changed all 52 of those cells. A separate check of the PNGs compared the exact coordinates of pixels that changed between the original and each control on the same renderer. Those sets matched between renderers in all 16 comparisons. For example, omitting the mode at 1× changed 71,162 pixels on the phone and 337,551 on the desktop. The phone's `dst` cell accounted for 5,490 of those pixels, but changed zero when the entire source was removed. The two source-over controls matched pixel for pixel on each renderer.

These results cover the mapped layer style with rectangular clips and a partially opaque parent. They do not verify `plus-darker`, image tints, individual canvas commands, curved clips or animation.

## Reproduce

Use Flutter 3.50.4, the repository Node toolchain and the normal macOS build prerequisites. From the repository root with dependencies installed, use a fresh output directory and a temporary copy of the host.

```sh
export DUI_FLUTTER_BLEND_OUT="$(mktemp -d)"
cp -R scripts/platforms/flutter-host "$DUI_FLUTTER_BLEND_OUT/host"
(cd "$DUI_FLUTTER_BLEND_OUT/host" && flutter pub get && flutter test --no-pub test/layer_blend_test.dart)
npm run build:native-map
manifest=adapters/render-gpui/tools/draw-models/Cargo.toml
cargo build --manifest-path "$manifest" --locked --bin draw-models --example flutter-blend
cargo run --manifest-path "$manifest" --locked --example flutter-blend
```

The [example](../../../adapters/render-gpui/tools/draw-models/examples/flutter-blend/main.rs) runs each distinct SDK field set through the existing converter and validates the complete v1 model. `native/facts.jsonl` stores those sets. The zero-based row indices in `native/cases.json` identify the inputs for each box. The viewport, measured boxes, source trees, paint settings and resolved environment come from Flutter. The host PNGs are used only for verification. The renderer gets the model alone.

The [scorer](../../../adapters/render-gpui/tools/draw-models/examples/flutter-blend/scores.rs) compares the unscaled RGBA arrays at each device scale. It records every differing RGB pixel, the count with any channel off by more than two, the largest channel difference and every alpha difference. It also compares the number of changed pixels against the original modes for each control, on each path. The reference and GPUI must agree on that count. The two visibility exceptions above are checked explicitly. `root` covers the whole window including the gaps. Geometry and diagnostic totals on a row refer to its entire scene. The [build digests](builds.txt) identify the two renderers. Each row of the whole-window tables includes the digest of the same input model supplied to both binaries.

## Independent layer omissions

The [attribution record](attribution.json) identifies the exact SDK inputs and records 52 comparisons. The [checker](../../../tools/check/examples/flutter-replay/blend/mod.rs) reads each viewport's `native/facts.jsonl` and `native/cases.json` and reconstructs the model through the converter. It uses only the `modes` and `omitted` Flutter PNGs at 1× and 2× as references. It draws the full scene and then removes just one layer declaration at a time. The SDK omission removes every named mode, so only the selected tile supplies its control. Every GPUI pixel outside that tile must stay unchanged.

A direct finding requires all four size and scale combinations for a mode. Each run checks all 107 boxes, exact alpha and the exact set of changed pixels. RGB differences may be at most two channel levels, and more than eight pixels must show a visible effect after edge tolerance. The [host ledger](../../../adapters/render-gpui/fixtures/platform-verdicts.json) counts each of the 13 modes once. The matrix reports them under Flutter host comparisons for `blendMode`. The web column still reports its assertion failures. The GPUI column keeps these cells unsupported because the web comparison failed. This evidence covers only the saved layers described above and excludes `plus-darker`.

To replay with the checked-in SDK captures, build both tools at the repository root, then run the command in the record. The checker compares fresh measurements and the exact host entries with the saved results and writes its outputs under a new scratch directory.

```sh
npm run build:native-map
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target --bin draw-models
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host flutter-layers --filter modes --check-ledger
```
