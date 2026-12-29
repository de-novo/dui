# Flutter horizontal lens focus and caret measurements

The [Flutter 3.50.4 test](../../../scripts/platforms/flutter-host/test/focus_controls_test.dart) captures 17 controls at 390×844 and 1440×920, each at 1× and 2×. The two controls directories contain public SDK values, measured boxes and 68 full windows. The dui directories contain 92 independent GPUI windows. The [input manifest](../../../rules/controls/measured/flutter-focus.v1.json) pins the reference files. Only the widget facts enter the converter.

[Direct comparisons](direct.json) include all six groups at each size and scale. Each passing comparison requires identical RGBA pixels across the full window for the original and changed values and for the removed declaration against its SDK control. Both amounts and omission must produce a visible change in each renderer. Every replay checks the frame and target geometry, the other declarations and the font measurements. Only the scrollbar can change the position of its child.

* RawMagnifier moves horizontally from +40 to −40 dp while the vertical component stays at 26 dp. Setting only the horizontal component to zero gives the same picture as removing only that declaration. The three bands identify which region is sampled. The previous zero-offset observation remains in the original ledger. This proves one direct cell and 34 alternative representations.
* EditableText uses a 14 dp cursor, an 18 dp cursor and the default one-line cursor. Nine measured font units retain the underlying one-line declaration. Removing each rewritten override restores the exact SDK default. Rewriting to lh would make the removal delete both declarations. The existing height proof and the general rejection of duplicate declarations remain intact.

The [172 conversion results](scores.json) cover both amounts and both corresponding deletions for every representation. Each of the 688 redraws must reproduce its direct or omitted control, including layout and measured font units. Missing faces and a face without 水 are rejected independently. The 44 new ledger entries include just one direct finding. The other 43 are equivalences.

## Open comparisons

The counts below are the number of pixels with any differing RGB channel at 1× and 2×, respectively. Both widths give the same counts. The full windows are opaque. Neither a tolerance nor a crop determines equality.

| Control | Original | Changed | Removed |
| --- | ---: | ---: | ---: |
| 7×13 cursor, radius 3 then 1 | 26 / 51 | 18 / 36 | 14 / 28 |
| 24×24 cursor, radius 10 then 6 | 70 / 136 | 36 / 81 | 0 / 0 |
| Cursor width 10 then 6 | 0 / 0 | 0 / 0 | 14 / 56 |
| RawScrollbar thickness 8 then 16 | 0 / 0 | 0 / 0 | 1722 / 6888 |

The small SDK cursor has partial coverage at its top and bottom even without rounding. These captures vary the output scale on the same test view. The [separate device ratio measurements](../flutter-caret/README.md) set the view density as well. The [earlier scores](https://github.com/de-novo/dui/blob/70513f0c0/.github/pr-evidence/flutter-focus-controls/direct.json) predate device row alignment. Enlarging it isolates the remaining difference at the curved edges. The default cursor width from the SDK is two logical pixels. Removing the explicit width in the model leaves one. Removing scrollbar thickness drops the painted thumb, while Flutter still paints its default thumb. These cases earn no credit. The [previous measurements](../flutter-metric-lengths/README.md) and their failed omissions are retained.

## Replay

Run at the repository root with Node 26 and Flutter 3.50.4. The SDK capture is optional when using the committed inputs. Omit the subshell and the host-data argument for an archive replay.

```sh
g=adapters/render-gpui
npm run build:native-map
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir "$g/target" --bin draw-models
export DUI_DRAW_FONTS="$PWD/$g/fonts"
export DUI_FOCUS_OUT="$(mktemp -d "$PWD/target/focus-controls.XXXXXXXX")"
(
  cd scripts/platforms/flutter-host
  flutter pub get
  flutter test --no-pub --reporter expanded test/focus_controls_test.dart
)
cp "$g/fixtures/platform-verdicts.json" "$DUI_FOCUS_OUT/ledger.json"
node "$g/scripts/compare-platform-pictures.mjs" --host flutter-focus --metric-lengths --host-data "$DUI_FOCUS_OUT" --out "$DUI_FOCUS_OUT/run" --proofs "$DUI_FOCUS_OUT/ledger.json"
cmp "$g/fixtures/platform-verdicts.json" "$DUI_FOCUS_OUT/ledger.json"
cmp "$DUI_FOCUS_OUT"/run/proof-*/scores.json .github/pr-evidence/flutter-focus-controls/scores.json
cargo test --locked -p dui-check --example flutter-replay -- --test-threads=1
node --test "$g/scripts/metric-lengths.test.mts"
```
