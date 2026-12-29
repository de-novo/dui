# Apple text fitting

GPUI painted the [390×844 point phone](gpui-780x1688.png) and [1440×920 point desktop](gpui-2880x1840.png) at two pixels per point. The compact comparisons below use the same text at the same scale on smaller canvases. The phone shows normal, tight and loose leading from top to bottom. The desktop adds three priority orders and two AppKit truncation widths.

| Canvas in pixels | Official host samples | GPUI | GPUI with one property removed per sample | Raw RGB differences, full → omitted |
| --- | --- | --- | --- | ---: |
| 390×844 | [iPhone](host-390x844.png) | [Full](gpui-390x844.png) | [Omitted](omit-390x844.png) | 11,059 → 15,216 |
| 1440×920 | [Catalyst and AppKit](host-1440x920.png) | [Full](gpui-1440x920.png) | [Omitted](omit-1440x920.png) | 23,040 → 51,480 |

The [14 measurements](measurements.tsv) include the three phone priority cases on the larger canvas. All 14 scored equal under the [default comparison](../../../adapters/render-gpui/scripts/compare-platform-pictures.mjs). Removing the named property changed 13 verdicts. The 151 pt AppKit label went from 0 to 84 differing pixels when a space stayed before the ellipsis. The 168 pt control still scored 0. The raw columns count a pixel once if any RGB channel differs from the official picture by more than two at that exact coordinate. An equal verdict allows edge differences.

The [recorded face](../../../rules/input/native-values/apple-system-font.v1.json) is upright, regular, default-design `.SFUI-Regular` on iOS 26.5 (23F77), phone idiom, at 15, 17, 18, 20, 28 and 34 pt only. These phone examples use 28 pt. The [Catalyst](../../../rules/controls/measured/uikit-values.v1.json) comparisons on macOS 26.5.2 (25F84) and [AppKit](../../../crates/dui-native-map/examples/bridge/value_cases/appkit.rs) comparisons with 17 pt Helvetica Neue on macOS 26.5 (25F71) use their own metrics.

## Reproduce on Apple silicon

From the repository root with the same fonts, run the following commands. The [original captures](source/) include both the [1×](source/appkit-values/pictures/text-before-space-light@1x.png) and [2×](source/appkit-values/pictures/text-before-space-light@2x.png) AppKit references. The replay uses existing iPhone and Catalyst captures and needs no simulator.

```sh
p=.github/pr-evidence/apple-text-fitting
(cd "$p/source" && shasum -a 256 -c ../source.sha256)
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
bash "$p/replay.sh"
cmp "$p/measurements.tsv" target/apple-text/measurements.tsv
for f in "$p"/*.png; do cmp "$f" "target/apple-text/$(basename "$f")"; done
```

[Replay](replay.sh) checks existing references before use and fills missing ones under `target/`. The [Rust helper](viewports.rs) removes only the named declaration from the second run’s expanded model. Both runs use the repository comparator and GPUI. The official panels place original RGB pixels at integer offsets. GPUI draws each whole viewport from the converted trees. The helper checks every RGB pixel against the corresponding standalone renders. No image is resized. Both full-size reference and omission panels are also generated under `target/apple-text/`.
