# Flutter Material theme measurements

The [host probe](../../../scripts/platforms/flutter-host/test/theme_test.dart) reads `Theme.of` inside the same Android Material 3 scene as the controls. It checks default, disabled, pressed, hovered and focused buttons in light and dark, with the SDK's Roboto fonts and text scale 1. Flutter 3.50.4 returned [46 color pairs and 15 text styles](../../../rules/controls/measured/flutter-theme.v1.json). The [generator](../../../tools/check/examples/flutter_theme.rs) uses Flutter's `onInverseSurface` for the look's `inverseOnSurface`. Control parts continue to select their own inks. The deprecated background, onBackground and surfaceVariant roles and the separate ribbon style retain their inherited status.

A chip inherits `labelLarge.height` of 1.43. At font sizes 14, 21 and 28 the style gives 20.02, 30.03 and 40.04 before layout. The host laid out 20, 30 and 40 pixels. The model keeps the fractional values through size overrides. Removing either `primary` or `labelLarge` restores the corresponding inherited-role warning.

## Results

All 134 official pictures reproduced byte for byte. Across the 67 light/dark pairs, the standard results stayed at 111 equal, 10 near, 5 different, 6 with missing text and 2 limited. All 12 fractional line pictures stayed equal.

- Inherited colors and text styles accounted for 316 warnings across 84 pictures. All 316 cleared. The remaining 16 pictures still report inherited glyphs or controls, or an undescribed filter variant. The measurements establish no new shapes or glyphs.
- Equal pictures without outstanding warnings, unchecked text, capture limits or skipped pixels rose from 44 to 90. Of these, 12 now have no channel difference over 2 at matching coordinates, up from 6.
- [Four changed GPUI pictures](changes.tsv) reduced the count of pixels with an RGB channel difference over 2 from 164,618 to 164,557 across the set. The other 130 GPUI PNGs kept their hashes. The comparator still leaves a text check open on each changed chip.

The [chip with an avatar](../../../scripts/platforms/flutter-host/test/dressed.dart) supplies its own fill, border and icon color. Excerpts omit the 8 px window margins. The full host-sized region matched the standalone GPUI draw byte for byte in both GPUI viewports. Only that region was compared with Flutter.

| Theme | Flutter | GPUI | GPUI viewports |
| --- | --- | --- | --- |
| Light | ![Light Flutter chip](light-official.png) | ![Light GPUI chip](light-gpui.png) | [390 × 844](light-390x844.png) · [1440 × 920](light-1440x920.png) |
| Dark | ![Dark Flutter chip](dark-official.png) | ![Dark GPUI chip](dark-gpui.png) | [390 × 844](dark-390x844.png) · [1440 × 920](dark-1440x920.png) |

## Repeat

Run from the repository root with `DUI_FLUTTER` set to the absolute path of Flutter 3.50.4's `bin/flutter`. Use a fresh host output directory. The first command produces the pictures and checks the existing control record. On the base commit `fa4dd41de` and with this change it reports the same drift for the “Name” label in `part.field_texts`. The host measures 33.457 × 12 and the record says 44.6094 × 16. Both runs emitted identical raw facts. The shared control record stays unchanged.

```sh
node scripts/platforms/flutter-controls.mjs --styles
```

```sh
export DUI_FLUTTER_FONTS="$(dirname "$DUI_FLUTTER")/cache/artifacts/material_fonts"
export DUI_FLUTTER_THEME="$PWD/target/flutter-host/theme.json"
(cd target/flutter-host/package && "$DUI_FLUTTER" test --no-pub test/theme_test.dart test/line_metrics_test.dart)
cmp "$DUI_FLUTTER_THEME" rules/controls/measured/flutter-theme.v1.json
cargo run --locked -p dui-check --example flutter_theme
cargo test --locked -p dui-check --example flutter_theme
cargo test --locked -p dui-core --lib -- controls::tests::
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
out=target/flutter-theme-proof
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host flutter-styles --out "$out/draw" --json "$out/results.json"
for theme in light dark; do
  for size in 390x844 1440x920; do
    printf '%s\t%s\t%s\t%s\t1\t1\n' "$out/draw/expanded/part.chip_avatar-material3-$theme.json" "$out/$theme-$size.png" "${size%x*}" "${size#*x}"
  done
done > "$out/viewports.tsv"
DUI_DRAW_FONTS="$DUI_FLUTTER_FONTS" adapters/render-gpui/target/debug/draw-models "$out/viewports.tsv"
```

To refresh the look after reviewing new measurements, replace the theme record with the probe output and run `cargo run --locked -p dui-check --example flutter_theme -- --write`.
