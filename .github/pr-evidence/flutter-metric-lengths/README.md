# Font-relative equivalents of Flutter size steps

The existing Flutter host proves `widthStep=length:dp` and `heightStep=length:dp` directly in `style.size_steps-material3`. [The test](../../../scripts/platforms/flutter-host/test/metric_lengths_test.dart) reuses that widget, including its child and both nonzero arguments. It places it in two explicit DefaultTextStyles with the repository's Droid Sans Fallback face. It also draws each step omitted and each step increased by half, leaving the other step alone.

The [checker](../../../adapters/render-gpui/scripts/metric-lengths.mts) verifies the existing direct findings and the widget's original SDK inputs. Flutter's tree alone goes through the native converter. Its measured rectangles and PNGs are comparison targets only. The [alternate lengths](../../../adapters/render-gpui/scripts/metric-lengths/proof.mts) are equivalent model values. Flutter does not set these units directly.

## What a successful run establishes

At each width and scale all five directly measured scenes have to match the three Flutter rectangles and every RGBA pixel. Both removing the declaration and using the second amount must visibly change the picture under the ordinary host mark test. Each alternative must produce the same layout and identical pixels as its directly measured scene at **both** amounts. Removing that alternative must give exactly the model of the corresponding omission, so the one omission render per axis serves all ten units.

An opt-in [draw-models diagnostic](../../../adapters/render-gpui/src/shared/font_unit_evidence.rs) reads the layout's actual lengths for one unit and checks them against the named face without a fallback cascade. The first face must contain x, zero and 水. The natural line, cap and x heights and both advances must agree. The element's root-relative measurements must also agree with the root. [The saved measurements](font-units.json) are a unit-test fixture only. Every proof run measures the font again. Neither the verifier nor the renderer uses a saved picture to compute a length.

The scope is a single independent declaration in a plain horizontal native context, with a known regular face and explicit sizes on the element and root. A missing face, Roboto Mono without 水, missing or stale root measurements, conditional or duplicate target declarations, and unresolved or unrenderable results cannot establish equivalence. Other properties, fonts and text configurations need their own evidence. The checker writes a new directory each time and never edits a shared verdict.

## Recorded comparison

[All 80 scores](scores.json) cover two properties, ten units, two viewports and two scales. The given, omitted and changed scenes all matched Flutter. Each of the 160 equivalent or changed-amount rewrites restored the respective direct result exactly. Eight negative draws rejected either a missing family or a face without the required glyph. No alternate form is credited as a direct finding.

| Viewport | Flutter | GPUI |
| --- | --- | --- |
| 390 × 844 | [1×](390x844/native/given-1.png) · [2×](390x844/native/given-2.png) | [1×](390x844/dui/given-1.png) · [2×](390x844/dui/given-2.png) |
| 1440 × 920 | [1×](1440x920/native/given-1.png) · [2×](1440x920/native/given-2.png) | [1×](1440x920/dui/given-1.png) · [2×](1440x920/dui/given-2.png) |

Each folder also includes all four controls at both scales. At 1× the standard visible mark count was 2,959 for omitting widthStep, 3,299 for omitting heightStep and 1,999 for changing either amount. At 2× the corresponding counts were 11,839, 13,199 and 7,999.

## Replay from the root

Use a Mac with the repository's Rust toolchain, the wasm32-unknown-unknown target and Node 26. These commands use the recorded raw inputs and references.

```sh
g=adapters/render-gpui
export CARGO_BUILD_JOBS=4
npm ci --ignore-scripts
npm run build:native-map
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir "$g/target" --bin draw-models
node --test "$g/scripts/platform-proofs.test.mjs" "$g/scripts/metric-lengths.test.mts"
node "$g/scripts/metric-lengths.mts"
```

To measure Flutter again, use Flutter 3.50.4 stable (framework `fd84ba6db8`, engine `9cd60c2018`, Dart 3.14.4) on PATH. After the build above, run the following from the repository root.

```sh
g=adapters/render-gpui
export DUI_METRIC_OUT="$(mktemp -d "$PWD/target/metric-reference.XXXXXXXX")"
export DUI_DRAW_FONTS="$PWD/$g/fonts"
(
  cd scripts/platforms/flutter-host
  flutter pub get
  flutter test --no-pub --reporter expanded test/metric_lengths_test.dart
)
node "$g/scripts/metric-lengths.mts" --host-data "$DUI_METRIC_OUT"
```

The printed proof directory holds the models, PNGs and individual renderer reports. It receives `scores.json` and `equivalences.json` only after all comparisons pass.
