# Font-relative lengths verified against Flutter

The existing Flutter host proves `widthStep=length:dp` and `heightStep=length:dp` directly in `style.size_steps-material3`. [The test](../../../scripts/platforms/flutter-host/test/metric_lengths_test.dart) reuses that widget, including its child and both nonzero arguments. It places it in two explicit DefaultTextStyles with the repository's Droid Sans Fallback face. It also draws each step omitted and each step increased by half, leaving the other step alone.

[The second host test](../../../scripts/platforms/flutter-host/test/metric_controls_test.dart) isolates four scrollbar insets, two caret offsets and the vertical lens focus. Each control uses the original measured dp amount and an explicit local and root font. These are new pictures of the same arguments in a controlled context. They do not claim that a whole app or the earlier small fixture has this font.

| Flutter control | Given amounts in dp | Other amounts in dp | What separates the effects |
| --- | --- | --- | --- |
| RawScrollbar | Top and bottom 6, leading and trailing sides 5 | 12 and 10 | Independent padding edges on a vertical track, with the active side on the left or right. The bar has finished fading in. |
| EditableText | x 6, y 4 | 12 and 8 | An empty, focused field with a visible cursor before its first blink. |
| RawMagnifier | y 26 | 14 | The lens samples red, green and blue bands at the given, changed and zero offsets. |

The narrow scroll range puts a thumb edge on a whole pixel in the reference scene. This tests how far an inset moves a bar or its end. It does not establish a general formula for fractional thumb lengths. The SDK supplies both coordinates of an offset and several edges at once. For each axis the replay requires the zero control, original and changed tree to be identical after removing only that declaration. It separately renders a true model omission and requires it to match the SDK zero control.

The [checker](../../../tools/check/examples/flutter-replay/lengths/mod.rs) verifies the existing direct findings and the widget's original SDK inputs. Flutter's tree alone goes through the native converter. Its measured rectangles and PNGs are comparison targets only. The [alternate lengths](../../../tools/check/examples/flutter-replay/metrics.rs) are equivalent model values. Flutter does not set these units directly.

## What a successful run establishes

Every control must match Flutter at both widths and scales, including every RGBA pixel and the frame and target rectangles. The size steps also check the child rectangle. Both removing the declaration and using the second amount must visibly change the picture under the ordinary host mark test. Each alternative must produce the same layout and identical pixels as its directly measured scene at **both** amounts. Removing that alternative must give exactly the model of the corresponding omission, so the one omission render per axis serves all ten units.

An opt-in [draw-models diagnostic](../../../adapters/render-gpui/src/shared/font_unit_evidence.rs) reads the layout's actual lengths for one unit and checks them against the named face without a fallback cascade. The first face must contain x, zero and 水. The natural line, cap and x heights and both advances must agree. The element's root-relative measurements must also agree with the root. [The saved measurements](font-units.json) are a unit-test fixture only. Every proof run measures the font again. Neither the verifier nor the renderer uses a saved picture to compute a length.

The scope is a single independent declaration in a plain horizontal native context, with a known regular face and explicit sizes on the element and root. A missing face, Roboto Mono without 水, missing or stale root measurements, conditional or duplicate target declarations, and unresolved or unrenderable results cannot establish equivalence. Other properties, fonts and text configurations need their own evidence. The checker writes a fresh directory each time. Only an explicit unfiltered `--proofs` run replaces the `flutter-styles@metrics` entry. It leaves ordinary Flutter findings and the web ledger alone.

## Recorded comparison

[All 360 scores](scores.json) cover nine properties, ten units, two viewports and two scales. The 720 rewrites restore both amounts. Each of the five groups also tests a missing face and missing glyph at every size and scale. All 90 findings are equivalent, with no new direct claims.

The archive contains the original SDK facts, measured rectangles, full Flutter pictures and the corresponding GPUI baselines. The replay draws the remaining GPUI images from scratch.

| Viewport | Flutter | GPUI |
| --- | --- | --- |
| 390 × 844 | [1×](390x844/native/given-1.png) · [2×](390x844/native/given-2.png) | [1×](390x844/dui/given-1.png) · [2×](390x844/dui/given-2.png) |
| 1440 × 920 | [1×](1440x920/native/given-1.png) · [2×](1440x920/native/given-2.png) | [1×](1440x920/dui/given-1.png) · [2×](1440x920/dui/given-2.png) |

The table shows the size steps. The adjacent `controls` folders hold the other Flutter scenes. Each `dui` folder holds the GPUI baselines and the four step controls at both scales. At 1× the standard visible mark count was 2,959 for omitting widthStep, 3,299 for omitting heightStep and 1,999 for changing either amount. At 2× the corresponding counts were 11,839, 13,199 and 7,999.

## Three controls without new credit

Every row below was checked at both widths. The counts are exact RGBA pixel differences between the Flutter default and GPUI with the explicit dp declaration removed. The counts were the same at each width.

| Omitted value | Flutter control | 1× | 2× | Reason to withhold credit |
| --- | --- | ---: | ---: | --- |
| `scrollbarThickness` | `leftNoWidth` | 1,722 | 6,888 | The default bar differs from Flutter's. |
| `caretWidth` | `caretNoWidth` | 14 | 56 | Flutter's default cursor is wider. |
| `caretHeight` | `caretNoHeight` | 0 | 0 | The input supplies a one-line default and an explicit height. Rewriting the height as `lh` would give two declarations for the same cell, so a cell omission could erase both. The single-declaration check refuses this target. |

For a repeat of this probe, use the full replay below. In each `<width>x<height>-<scale>` directory take `left/left.json` or `caret/caret.json`. Apply `withoutCell` from [platform-proofs.mjs](../../../adapters/render-gpui/scripts/platform-proofs.mjs) to `components[0].root` with `style.<property>=length:dp`. Draw the resulting model at the same dimensions and scale with the same fonts. Compare its RGBA bytes against `controls/<Flutter control>-<scale>.png` in the corresponding archive. The GPUI omissions are saved as `dui/omitted-<property>-<scale>.png`. This diagnostic is separate from the 90 findings.

## Replay from the root

Use a Mac with the repository's Rust toolchain, the wasm32-unknown-unknown target and Node 26. These commands use the recorded raw inputs and references.

```sh
g=adapters/render-gpui
export CARGO_BUILD_JOBS=4
npm ci --ignore-scripts
npm run build:native-map
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir "$g/target" --bin draw-models
node --test "$g/scripts/platform-proofs.test.mjs"
cargo test --locked -p dui-check --example flutter-replay lengths:: -- --test-threads=1
node "$g/scripts/compare-platform-pictures.mjs" --host flutter-styles --metric-lengths
# A single group can be checked independently.
node "$g/scripts/compare-platform-pictures.mjs" --host flutter-styles --metric-lengths --filter style.lens_focus-material3
```

To measure Flutter again, use Flutter 3.50.4 stable (framework `fd84ba6db8`, engine `9cd60c2018`, Dart 3.14.4) on PATH. After the build above, run the following from the repository root.

```sh
g=adapters/render-gpui
export DUI_METRIC_OUT="$(mktemp -d "$PWD/target/metric-reference.XXXXXXXX")"
export DUI_DRAW_FONTS="$PWD/$g/fonts"
(
  cd scripts/platforms/flutter-host
  flutter pub get
  flutter test --no-pub --reporter expanded --concurrency=1 test/metric_lengths_test.dart test/metric_controls_test.dart
)
cp "$g/fixtures/platform-verdicts.json" "$DUI_METRIC_OUT/ledger.json"
node "$g/scripts/compare-platform-pictures.mjs" --host flutter-styles --metric-lengths --host-data "$DUI_METRIC_OUT" --proofs "$DUI_METRIC_OUT/ledger.json"
cmp "$g/fixtures/platform-verdicts.json" "$DUI_METRIC_OUT/ledger.json"
```

The printed proof directory holds the models, PNGs and individual renderer reports. It receives `scores.json` and `equivalences.json` only after all comparisons pass.
