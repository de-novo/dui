# Android control tints

All 31 [Android XML layouts](../../../scripts/platforms/android-host/app/res/layout) in light and dark at 2× were compared with the same layoutlib references. The standard comparator went from 56 equal and 6 different on `ff3bc2350` to 62 equal with the changes in `3be4436fb`. The other 56 GPUI PNGs stayed byte-identical. [All scores and SHA-256 hashes](layouts.tsv) include the complete GPUI frames and the original host pictures. The reference pictures stay outside the repository per the [platform inventory](../../../docs/en/platform-inventory.md).

The last column counts a pixel once if any RGB channel differs by more than 2 at the same coordinates inside the host image. The standard comparator tolerates differences that this count includes.

| Source and theme | GPUI before | GPUI after | Standard | Direct RGB |
| --- | --- | --- | ---: | ---: |
| Checked text, light | ![](before-check_mark_tint-light.png) | ![](after-check_mark_tint-light.png) | 1,972 → 0 | 2,231 → 355 |
| Checked text, dark | ![](before-check_mark_tint-dark.png) | ![](after-check_mark_tint-dark.png) | 2,012 → 0 | 2,240 → 372 |
| Progress, light | ![](before-progress_tints-light.png) | ![](after-progress_tints-light.png) | 5,108 → 0 | 5,112 → 48 |
| Progress, dark | ![](before-progress_tints-dark.png) | ![](after-progress_tints-dark.png) | 5,096 → 0 | 5,112 → 30 |
| Seek bar, light | ![](before-seek_bar_tints-light.png) | ![](after-seek_bar_tints-light.png) | 566 → 0 | 634 → 70 |
| Seek bar, dark | ![](before-seek_bar_tints-dark.png) | ![](after-seek_bar_tints-dark.png) | 564 → 0 | 646 → 82 |

## What changes the picture

- A framework multiple-choice indicator draws an 18 dp box in a 32 dp target. The 14 sp label starts at the leading edge. The checked box uses the mark tint and the unchecked box uses it on the outline. Without an indicator the same tint draws nothing. The converter keeps a missing app theme drawable as an unresolved fact.
- The horizontal progress view measures 16 dp high and the seek bar 18 dp with `wrap_content`. Their tracks are 4 and 2 dp high respectively. The resolved look gives the remaining and secondary fills their own opacity, 0x42 in light and 0x4d in dark. This multiplies the source alpha. The filled portion keeps its own color and alpha.
- [Independent layoutlib and GPUI samples](isolated.tsv) use physical pixels from the upper left. The `base` cases reproduce the original captures. The `plain` cases remove all tint attributes. The `other` cases replace red with blue `#204080` and green with translucent orange `#80c06020` in Android notation. The active pixels change from `#c04020` to `#204080` on both sides and revert to the theme colors when untinted. The remaining orange track at x=265 is `#e7dada` on the light host and `#e7dbda` in GPUI. In dark it is `#30241f` and `#31241f`. The `unchecked` case changes only the checked state. The `nomark` case removes only the drawable.
- Extra XML cases went through layoutlib and the same Android conversion, control expansion and GPUI drawing with the base canvas and text slot. Each original XML reproduced its host PNG and GPUI pixels before testing variants. Setting `android:enabled="false"` produced identical host PNGs for all three controls in both schemes, so these captures do not establish disabled-state behavior. Custom theme drawables and other Android versions remain unverified.

## Viewports

Only the outer canvas dimensions change. For both revisions the host-sized region matched the corresponding standalone GPUI draw exactly at both sizes. The host comparison covers that region only. These are static paint changes.

| Layout | 390 × 844 | 1440 × 920 |
| --- | --- | --- |
| Checked text | [Light](check_mark_tint-light-390.png) · [Dark](check_mark_tint-dark-390.png) | [Light](check_mark_tint-light-1440.png) · [Dark](check_mark_tint-dark-1440.png) |
| Progress | [Light](progress_tints-light-390.png) · [Dark](progress_tints-dark-390.png) | [Light](progress_tints-light-1440.png) · [Dark](progress_tints-dark-1440.png) |
| Seek bar | [Light](seek_bar_tints-light-390.png) · [Dark](seek_bar_tints-dark-390.png) | [Light](seek_bar_tints-light-1440.png) · [Dark](seek_bar_tints-dark-1440.png) |

## Repeat the comparison

Use the recorded pictures under `target/android-host/layouts/pictures` or generate them with the [layoutlib setup](../../../scripts/platforms/android-controls.mjs) and `node scripts/platforms/android-controls.mjs --layouts`. The layoutlib Roboto-Regular.ttf used here has SHA-256 `d5633ff957d2ecb1ce7716e86e11057091c3526042efe16fe1f65dfc06a65551`. Keep the same reference directory, font, renderer and device scale on each revision. The internal rule tables are compiled into the expander, so rebuild it on each revision.

```sh
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
node scripts/platforms/android-look.mjs
tag=$(git rev-parse --short HEAD)
DUI_DRAW_BOXES=1 node adapters/render-gpui/scripts/compare-platform-pictures.mjs \
  --host android-layouts --out "target/android-$tag" --json "target/android-$tag.json"
```
