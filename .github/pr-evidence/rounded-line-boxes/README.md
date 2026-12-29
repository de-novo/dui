# Boxes sized by a rounded line

Flutter 3.50.4 lays out the label in these controls at 20 logical pixels tall. The [official host probe](line_boxes_test.dart) reads the child render boxes directly. The avatar and delete slots are both 20 × 20. In the expanded v1 model the slots use `1lh` and inherit `fontMetricsRounding: line` with `pixelSnapping: none`. GPUI already laid out the text at 20 but gave each slot the full 20.02 logical pixels. That moved the label when the avatar was present and shifted the centered delete glyph even without an avatar.

The [recorded boxes](geometry.json) give the node and its x, y, width and height, in logical pixels. For the disabled input with an avatar, the label now starts at x = 45, where Flutter placed it. The slot starts at y = 22. The physical shape is 38 pixels tall. At both device scales the model retains 20.02sp. Resetting only the `lh` slots to `fontMetricsRounding: auto` in a separate control reproduced the six pre-fix dark PNGs byte for byte.

## Measured differences

The [measurements and PNG hashes](samples.tsv) cover both appearances and both scales. A pixel counts when any raw RGB channel differs from Flutter by more than 2 at the same coordinate. The sum columns count the absolute errors in all three channels. The comparison uses uncropped host pictures with their 8-point margin. Before is the expanded model rendered on fb15ac9ef. After uses that same model and the corrected shared layout.

| Case in dark appearance | 1× before → after | 2× before → after | Flutter 2× | GPUI before 2× | GPUI after 2× |
| --- | ---: | ---: | --- | --- | --- |
| Disabled input with avatar | 181 → 174 | 440 → 399 | ![Flutter](avatar-flutter-2x.png) | ![Before](avatar-before-2x.png) | ![After](avatar-after-2x.png) |
| Disabled input without avatar | 178 → 174 | 428 → 399 | ![Flutter](remove-flutter-2x.png) | ![Before](remove-before-2x.png) | ![After](remove-after-2x.png) |
| Styled avatar | 182 → 205 | 495 → 493 | ![Flutter](styled-flutter-2x.png) | ![Before](styled-before-2x.png) | ![After](styled-after-2x.png) |

The [short comparison](line-boxes.mp4) shows the first row at 6× nearest-neighbor magnification, in the order before, after, Flutter. Measurements use the original PNGs.

The corrected geometry does not guarantee fewer differing pixels. In light appearance at 1× the counts rose from 253 to 255, 254 to 255 and 180 to 214 respectively. Across 18 input cases at each scale, the corrected output reproduced all 36 earlier 20sp reference renders byte for byte. Relative to the fractional model before this fix, raw counts increased in 18, decreased in 14 and stayed equal in four. The standard comparison for the inputs and styled cases kept the same verdicts at both scales, with 37 equal and three near. Its separate count of input pictures with differing text rose from two to five at 1×.

There is still a label width difference of about 0.012 logical pixels. The styled avatar's inner icon box remains 24 × 24 in GPUI and 18 × 18 in Flutter. The removable inputs' close glyph is supplied by the Material look. The result establishes slot geometry only.

## Full viewport captures

These are original 1× screenshots. The source [input widgets](../../../scripts/platforms/flutter-host/test/options.dart) and [styled widget](../../../scripts/platforms/flutter-host/test/dressed.dart) keep their intrinsic sizes and the same window margin at both widths. The GPUI screenshots change only the expanded window's width and height.

| Case | Flutter 390 × 844 | GPUI 390 × 844 | Flutter 1440 × 920 | GPUI 1440 × 920 |
| --- | --- | --- | --- | --- |
| Input with avatar | [Flutter](avatar-390-flutter.png) | [GPUI](avatar-390-gpui.png) | [Flutter](avatar-1440-flutter.png) | [GPUI](avatar-1440-gpui.png) |
| Input without avatar | [Flutter](remove-390-flutter.png) | [GPUI](remove-390-gpui.png) | [Flutter](remove-1440-flutter.png) | [GPUI](remove-1440-gpui.png) |
| Styled avatar | [Flutter](styled-390-flutter.png) | [GPUI](styled-390-gpui.png) | [Flutter](styled-1440-flutter.png) | [GPUI](styled-1440-gpui.png) |

## Reproduction

Use the repository toolchains and set `DUI_FLUTTER` to the Flutter 3.50.4 executable. The host test writes the actual Flutter boxes, viewport images and independent 1× and 2× control images. From the repository root run

```sh
set -eu
run=$(mktemp -d)
cp -R scripts/platforms/flutter-host "$run/package"
cp .github/pr-evidence/rounded-line-boxes/line_boxes_test.dart "$run/package/test/"
export DUI_FLUTTER_OUT="$run/official"
export DUI_FLUTTER_FONTS="$(dirname "$DUI_FLUTTER")/cache/artifacts/material_fonts"
(cd "$run/package" && "$DUI_FLUTTER" pub get && "$DUI_FLUTTER" test --no-pub test/line_boxes_test.dart)
npm ci --ignore-scripts
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
DUI_FLUTTER_KINDS=chip node scripts/platforms/flutter-controls.mjs
node scripts/platforms/flutter-controls.mjs --styles
export DUI_DRAW_BOXES=1
for scale in 1 2; do
  node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host flutter --filter chip.input --scale "$scale" --out "$run/inputs-$scale"
  node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host flutter-styles --filter part.chip_avatar --scale "$scale" --out "$run/styled-$scale"
done
```

Compare each folder's `dui/*.png` and `dui/*.png.json` with the corresponding Flutter picture and boxes. To reproduce the viewport captures, keep each `expanded` model next to its icon font, set the root window's width and height declarations to the viewport dimensions, and draw it with the same [draw-models](../../../adapters/render-gpui/tools/draw-models/src/main.rs) command at scale 1 with `DUI_DRAW_FONTS="$DUI_FLUTTER_FONTS"`.
