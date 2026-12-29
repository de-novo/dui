# Flutter caret measurements

The Flutter 3.50.4 test host using Android styling and GPUI drew independent opaque windows at 390×844 and 1440×920. The device pixel ratios were 1 and 2. The counts below include any difference in any channel over the entire window. The clips sequence actual GPUI captures. Only the PNGs enter comparisons.

## Material TextField

The [Material host](../../../scripts/platforms/flutter-host/test/material_caret_test.dart) omits the constructor argument or sets it to 6 or 10 dp. The default measures 2 dp. The control adapter receives the widget facts and literal controller. The comparison removes the width declaration from both converted trees and requires each result to equal the converted omitted tree. It then expands the same models with the old and new looks. The old look is from `70513f0c0`. Focused fields have a 24 dp bar, including the branch for a populated text slot.

[All 48 comparisons](material.json) include the default, the alternate and both unrelated states. Each empty window matches the SDK exactly. All 16 authored focused widths improve. All 32 omitted, idle or disabled results retain the previous pixels. The 10 dp empty case removes 192 differing pixels at 1× and 768 at 2×. The 6 dp case removes 96 and 384, respectively.

| Window | Old | New | SDK | Width changes |
| --- | --- | --- | --- | --- |
| 390×844 | [Before](390x844/before.png) | [After](390x844/after.png) | [Flutter](390x844/sdk.png) | [Clip](390x844/width.mp4) |
| 1440×920 | [Before](1440x920/before.png) | [After](1440x920/after.png) | [Flutter](1440x920/sdk.png) | [Clip](1440x920/width.mp4) |

The text “Ada” retains 186 differing pixels at 1× and 551 at 2× with each width. At 2× the SDK caret begins at x=62 dp and GPUI at 61.5 dp. The adapter reports an interior controller insertion as unresolved. No new selection or position contract is inferred from this experiment.

## EditableText

The [EditableText host](../../../scripts/platforms/flutter-host/test/caret_controls_test.dart) measures the public insertion rectangle, field frame and selection separately from style conversion. It uses a 240 dp field, Droid Sans Fallback at 15, 20, 23 and 32 dp, a repeated CJK character and Latin text. The input receives the widget values. The selection is recorded for comparison only. The `utf16` column records the collapsed controller offset, and the rectangle columns give x, y, width and height in dp. The SDK cursor is local to the field.

The [old measurements](before.tsv) and [new measurements](editable.tsv) contain 232 SDK windows plus 32 declaration removals. A default constructor supplies a 2 dp cursor and paints below text. Removing the converted width from a bare input leaves 1 dp. Removing the explicit layer leaves the ordinary bar above text. Both renderers change the picture when the layer changes, but the glyph pixels differ. At 15 dp the whole input starts 3 dp too low. These controls remain open. None of the measurements extend the support ledger.

## Device rows

An explicit height centers the bar before its upper edge is rounded to a row on the target screen. The requested height is preserved. A 13 dp cursor in a 30 dp line starts at y=9 at 1× and y=8.5 at 2×. At each width the 1× square case drops from 14 differing pixels to zero. Radii of 1 and 3 dp drop from 18 and 32 to 4 and 20. At 2× the square control was already exact, and the curved edges still differ by 12 and 36 pixels. The 24×24 controls also retain their edge differences. The [earlier focus suite](../flutter-focus-controls/README.md) changes capture scale on a single view without setting the view density.

| Window | Old | New | SDK | Row change |
| --- | --- | --- | --- | --- |
| 390×844 | [Before](390x844/row-before.png) | [After](390x844/row-after.png) | [Flutter](390x844/row-sdk.png) | [Clip](390x844/row.mp4) |
| 1440×920 | [Before](1440x920/row-before.png) | [After](1440x920/row-after.png) | [Flutter](1440x920/row-sdk.png) | [Clip](1440x920/row.mp4) |

The [24 regression controls](other.json) compare existing GTK cursor color and ratio, Compose BasicTextField, and Flutter cursor size and both layers. Before (`3aaabe37c`) and after (`c53705fbd`) have identical full-window RGBA hashes, layout boxes and text reports at both sizes and scales. These check for rendering changes without awarding new platform coverage.

## Replay

From the repository root with Flutter 3.50.4 and Node 26, run the following commands on a Mac with the installed test fonts. The SDK and the renderer share the font files. Rendering never reads the reference pixels. To reproduce history, the raw before pictures use the renderer from `8ca3df502`, and the earlier focus comparisons remain at [70513f0c0](https://github.com/de-novo/dui/tree/70513f0c0/.github/pr-evidence/flutter-focus-controls).

```sh
set -eu
g=adapters/render-gpui
e=.github/pr-evidence/flutter-caret
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir "$g/target" --bin draw-models
o=$(mktemp -d "$PWD/target/caret.XXXXXXXX")
mkdir "$o/prior"
cp rules/controls/*.v1.json "$o/prior/"
git show 70513f0c0:rules/controls/flutter.v1.json > "$o/prior/flutter.v1.json"
export DUI_DRAW_BOXES=1 DUI_DRAW_FONT_UNITS=1
export DUI_DRAW_FONTS="$PWD/$g/fonts"
export DUI_FLUTTER_FONTS="$(dirname "$(realpath "$(command -v flutter)")")/cache/artifacts/material_fonts"
export DUI_MATERIAL_CARET_OUT="$o/material" DUI_CARET_OUT="$o/editable"
(
  cd scripts/platforms/flutter-host
  flutter pub get
  flutter test --no-pub test/material_caret_test.dart test/caret_controls_test.dart
)
DUI_DRAW_FONTS="$DUI_FLUTTER_FONTS" cargo run --locked -q -p dui-check --example flutter-replay -- compare "$o/material" "$o/m" "$o/prior"
DUI_DRAW_FONTS="$DUI_FLUTTER_FONTS" cargo run --locked -q -p dui-check --example flutter-replay -- other "$o/material" "$o/other"
cargo run --locked -q -p dui-check --example flutter-replay -- editable "$o/editable" "$o/r"
cmp "$o/m/material.json" "$e/material.json"
cmp "$o/r/editable.tsv" "$e/editable.tsv"
cmp "$o/other/other.json" "$e/other.json"
cargo test --locked -p dui-check --example flutter-replay -- --test-threads=1
```
