# Switch thumb tint

The [UIKit value case](../../../crates/dui-native-map/examples/bridge/value_cases/controls.rs) sets a checked switch’s `thumbTintColor` to `#0060e0`. Mac Catalyst and the simulated iPhone keep the knob white, as [recorded for iOS 26](../../../docs/en/platform-inventory.md). The converted model keeps `controlThumbColor: #0060e0ff` in both runs. The extra blue fill came from the whole-control fallback during control expansion.

GPUI output on `73f4f8fc7` and `9b56a33df`, using the same converted inputs and 2× host captures. The last column adds an explicit red thumb background to the model to test part precedence independently of UIKit.

| Host | Before | After | Explicit part |
| --- | --- | --- | --- |
| iPhone | ![Blue knob on green](iphone-values-before.png) | ![White knob on green](iphone-values-after.png) | ![Red knob on green](iphone-values-explicit.png) |
| Mac Catalyst | ![Blue knob on blue](uikit-values-before.png) | ![White knob on blue](uikit-values-after.png) | ![Red knob on blue](uikit-values-explicit.png) |

The standard comparator counted 3,112 differing pixels on iPhone and 3,116 on Catalyst before the fix, zero on each after. A separate comparison at identical coordinates in each 190×120 image counts a pixel when any RGB channel differs from the host by more than 2. That count fell from 3,388 to 512 on iPhone and from 3,404 to 528 on Catalyst. Removing just the whole-control tint now gives a byte-identical GPUI PNG to the tinted GPUI result in both cases. The checked track at (55, 60) remains `#34c759` and `#0088ff` respectively. The 2× Catalyst host picture with no tint (`switch-checked-light`) matches the tinted host picture exactly after removing the extra 8 pt margin around the value case.

The [390×844 iPhone](iphone-390x844.png) and [1440×920 Catalyst](catalyst-1440x920.png) captures use the same converted trees with only the outer canvas resized. At 2× the top left 190×120 pixels of each viewport match its standalone GPUI image exactly. The host comparison covers only the control area.

## Repeating the check

Use the host pictures from `scripts/platforms/value-cases.mjs` for Catalyst and its `--iphone` run for iPhone. With those pictures in place, run from the repository root on macOS.

```sh
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
cargo test --locked -p dui-core --lib controls::tests::parts::
for host in uikit-values iphone-values; do
  node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host "$host" \
    --filter control-slider-thumb,control-slider-track,control-progress-track,control-switch-thumb \
    --out "target/tint-green/$host" --json "target/tint-green/$host.json"
done
shasum -a 256 -c .github/pr-evidence/uikit-switch-tint/source.sha256
```

[Input hashes](source.sha256) identify the captures and unexpanded models. The [35 light-scheme probes](tints.tsv) use image pixels from the top left at 2× for UIKit and Android, 1× for Compose and Flutter. Each probe removes one property or all part declarations from one named input in the converted model, then runs `expand_controls` and `draw-models` again with the same look and screen settings. The unmodified replay matched each original GPUI image. The last two columns count exact RGB differences from the corresponding removal within the host bounds. A zero is expected for the UIKit switch tint and for the weaker Flutter theme track underneath an explicit active track.

The other 56 of 58 GPUI pictures were byte-identical across revisions. The full set after the fix had 49 equal, 3 near and 6 different pictures with the default comparator and Flutter SDK fonts. Android’s two `seek_bar_tints` and two `progress_tints` pictures still differ. The inactive track paints opaque green where layoutlib shows a translucent tint, and the progress bar is too high. The two Flutter `switch_icon` pictures still differ. Both dark Compose switches and the light Flutter switch tile are near. These results do not establish parity for other states or OS versions.

The [subsequent Android comparison](../android-control-tints/README.md) covers the track and check mark changes made after this run.
