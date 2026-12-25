# Whole-line metrics in Flutter

[Mobile in GPUI](gpui-390x844.png) and [Flutter](flutter-390x844.png) · [Desktop in GPUI](gpui-1440x920.png) and [Flutter](flutter-1440x920.png) · [Comparison clip](comparison.mp4)

The left side of the clip stays on Flutter. The right side switches every two seconds between GPUI without and with `fontMetricsRounding: line-from-bottom` on the six paragraphs. The red rule follows the text in normal flow. Watch the last line and the rule.

[The host](../../../scripts/platforms/flutter-host/test/styles.dart) draws six lines of 14 px Roboto with each of two leading distributions. At factors 1.6 and 1.61, the lines advance by 22 and 23 logical px. With a text scale of 1.25 and a factor of 1.63, they advance by 29 px. [TextPainter output](baselines.txt) records the alphabetic distance and the six line baselines separately.

The [measurements](measurements.csv) cover light and dark at 1× and 2×. The verdict comes from the repository's unchanged host comparison. Heights are logical px. The ink columns list the first pixel row of each line, counting from the top of the picture including its margin. A row counts when its blue channel differs from the background by more than 64. `changedPixels` counts pixels with a difference above 24 in any RGB channel between two GPUI renders of the same model, removing only the rounding declaration for the second render. These extra measurements have no role in assigning verdicts.

## Reproduction

With the repository's native converter, `expand_controls` and `draw-models` built, set `DUI_FLUTTER` to Flutter 3.50.4's executable and run from the repository root.

```sh
node scripts/platforms/flutter-controls.mjs --styles --write
for scale in 1 2; do
  node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host flutter-styles \
    --scale "$scale" --filter style.line_ --out "target/lines-$scale" --json "target/lines-$scale.json"
done
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host flutter-styles --proofs target/flutter-line-proofs.json
export DUI_FLUTTER_FONTS="$(dirname "$DUI_FLUTTER")/cache/artifacts/material_fonts"
(cd target/flutter-host/package && "$DUI_FLUTTER" test --no-pub test/line_metrics_test.dart)
```

The [viewport wrapper](line_viewports.dart) arranges the same widgets and their input facts for the screenshots. To capture it separately, place it beside `styles.dart` in the host test directory and import it from `host_test.dart`. Use `viewportSpecs` as the styles list for that run and filter the comparison to `style.viewport_`. Keep that capture separate from the measured cases used for proofs.
