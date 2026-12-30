# Android layout lengths

Layoutlib 17.1.1 (Android 17, light device theme, en-US) inflated [27 XML layouts](source/res/layout) in an ordinary clipping FrameLayout. Each alternate changes one attribute and each omission removes it. The stroke pairs share a drawable template and have separate copies for each modification. The [host](../../../scripts/platforms/android-host/src/dui/host/LengthWindows.java) records the [geometry](geometry.txt) in physical pixels as left, top, width, height, scrollX and scrollY. At both 390×844 and 1440×920, each at 1× and 2×, all originals also match the retained Android host crops, including the 8 dp margins.

[SDK windows](source/sdk) and [GPUI windows](dui) are complete and unscaled. In the [direct comparison](direct.json), direct and measured count different RGBA pixels for original, alternate and omitted input. Deleted compares raw model removal with SDK omission. Changed counts SDK differences between original and alternate, original and omitted, then alternate and omitted. A renderer report blocks proof even when pixels agree.

## Verified offsets

The horizontal layout requests 27 dp, 12 dp and omission. The vertical layout requests 41 dp, 16 dp and omission. Both have a 120×84 dp scrollport. The converter reads the layout and drawable XML. The host file uses the Android native language marker, Kotlin, to select native text metrics. The only added font context is a separate model control using Droid Sans Fallback at 16 px locally and 18 px at the root for non-text layouts. All original, alternate and omitted offset pictures remain exact with that context. The SDK does not consume metric units.

The [replay](scores.json) measures ch, ex, cap, ic and lh on the resolved local and root fonts. Percent uses the corresponding scrollport dimension, checked against the actual box. Across both offsets, 176 unit substitutions and 176 deletions preserve pixels, boxes, text and font measurements. All 32 missing-face and missing-glyph controls reject measurement. The [findings](findings.json) preserve all 22 offset results.

## Fading edges

This batch combines the renderer at `75fee909669f645f8dc919f7e89bcdfcecec45ef` and the proof at `61f8c83d7042777dd57240bbbfa7b9b3d5ee80d5`. The 24 dp and 18 dp fades and omission match exactly in both font contexts. Deleting the length restores the 12 dp default. Eighty substitutions and 80 deletions preserve pixels, boxes, text and font measurements across the ten local and root metric units. These ten findings are additional to the 22 offset findings. The SDK receives only Android dimensions.

The [48 negative controls](negative-controls.tsv) include 16 fade controls. All reject the requested unavailable face or glyph. On each of four missing local face runs the nested View also reports that it cannot resolve font extent padding. The Android check requires that exact symptom for those four cases alone and rejects any extra issue. All eligible pictures still pass the shared readiness check. The SDK source files, 24 offset pictures, offset comparison rows, offset unit scores and offset findings are unchanged.

## Open controls

Square strokes match both amounts of each property and XML omission. Removing one model declaration still differs from Android's zero gap or solid stroke. Rounded outlines retain differences. Left scrollbar thickness matches at 10, 6 and the default 4 dp, but enabled bars still report runtime position and fading. The SDK label does not distinguish the original 7 sp auto-size step from omission, and GPUI text differs. These groups supply no findings.

## Integration order

The [first combined publication](https://github.com/de-novo/dui/tree/06d0c0125a23575cf24f5308d75ec3462078041d/.github/pr-evidence/android-lengths) combines the [inset publication](../web-decoration-insets/README.md) at `eb9a0dd600c21084486091d837a72ce567785a4f` and the [Android publication](https://github.com/de-novo/dui/tree/d0068a1ba78a34efb5e1c2e7f96f7495233e02f1/.github/pr-evidence/android-lengths) at `d0068a1ba78a34efb5e1c2e7f96f7495233e02f1`. Both descend from the 114-case publication at `440c5c082a897726f3939678f0b8b7c77e5a1689`.

The [inset audit](https://github.com/de-novo/dui/blob/39f9d9c4570695a292a5914938cfd530a1a65f11/tools/check/examples/android-controls/registration.rs) checked exactly 37 changes per logical edge in the web and GPUI columns, all 74 Chrome verdicts and their two sets of measurements. It required unchanged Android and Compose findings at the inset pin. At the next base, `45972090b38e49ba2fac0a9571fc28e776f18c67`, the compiled-input attribution changes the Web totals to 610 linked CSS inputs and 332 dedicated properties. That base keeps the same measured renderer column and host ledger as the inset publication. The Android audit compared this publication against that newer base. Only the ten fade equivalents changed the measured counts, from 7,446 to 7,456 of 8,359 style cells. Both publications have 370 complete properties after excluding unresolved placeholders. Use the [inset replay](../web-decoration-insets/README.md#replay) to draw the independent Chrome controls. Use the integrated replay below for Android and Compose. To verify the Android-only publication, run the instructions in its linked checkout at `d0068a1ba`.

## Integrated replay

Use a macOS checkout of this publication with Node 26, installed workspace dependencies, JDK 21 in `JAVA_HOME`, the repository Rust toolchain and its wasm32-unknown-unknown target. Use the full Git history including all publication pins below. Run from the repository root. The [window pairs and two clips](../android-edges/README.md) also show the extra scroll positions and describe how to reproduce the renderer-only measurements.

```sh
set -eu
root=$PWD
g=adapters/render-gpui
a=.github/pr-evidence/android-lengths
mkdir -p target
work=$(mktemp -d "$root/target/android-publication.XXXXXXXX")
export CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR="$work/map"
export DUI_ANDROID_HOST="$work/layoutlib" DUI_DRAW_FONTS="$work/compose-fonts"
sh scripts/platforms/android-host/setup.sh "$DUI_ANDROID_HOST"
mkdir "$DUI_DRAW_FONTS"
cp "$DUI_ANDROID_HOST"/platform/data/fonts/{ComingSoon,Roboto-Regular}.ttf "$DUI_DRAW_FONTS/"
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls --target-dir "$root/target"
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir "$g/target" --bin draw-models
bash "$a/replay.sh" "$work/replay"
node --test --test-concurrency=2 "$a/../compose-style-controls/controls.test.mjs" "$g/scripts/compose-lengths.test.mjs"
cargo test --locked -p dui-check --example android-controls
```

[Replay](replay.sh) calls the two proof writers, compares the 12 retained Compose pictures and all 108 Android pictures byte for byte and requires the private ledger to reproduce the tracked one. The [registration audit](https://github.com/de-novo/dui/blob/39f9d9c4570695a292a5914938cfd530a1a65f11/tools/check/examples/android-controls/registration.rs) is no longer part of the replay. It ran the original check on the exact files from `440c5c082a897726f3939678f0b8b7c77e5a1689`. It then compared the findings, ledger, column and entire matrix of this publication against the compiled-input base with precisely ten more Android equivalents. The 22 offset findings, their scores, direct rows and 24 pictures stayed identical. To run it again, use a checkout from before its removal, such as `39f9d9c4570695a292a5914938cfd530a1a65f11`. The audit reads the files of its checkout, and later work changed several of them on purpose, starting with [#2012](https://github.com/de-novo/dui/pull/2012). At `39f9d9c4570695a292a5914938cfd530a1a65f11` it therefore stops with `web gains changed`. The [input fingerprints](../../../rules/controls/measured/android-lengths.v1.json) bind the source XML and SDK windows.

For fresh Android SDK verification and regeneration, continue in the same shell. The following commands rewrite the generated files in this checkout. To reuse offline dependencies, copy the layoutlib jars to `$DUI_ANDROID_HOST/jars` before running setup above.

```sh
cargo run --locked -q -p dui-check --example android-controls -- lengths-host "$work/fresh" > "$work/geometry.txt"
diff -qr "$work/fresh" "$a/source"
cmp "$work/geometry.txt" "$a/geometry.txt"
cargo run --locked -q -p dui-check --example android-controls -- check --host-data "$work/fresh" --out "$work/publish" --proofs "$g/fixtures/platform-verdicts.json"
unset CARGO_TARGET_DIR
npm run generate:column
npm run docs:column
npm run support:matrix
npm run check:column
npm run docs:column -- --check
npm run support:matrix -- --check
git diff --exit-code
```

## Historical replay

For the original 114 additions, use a separate clean checkout at `440c5c082a897726f3939678f0b8b7c77e5a1689` with its parent history, including the comparison base `019de562662aa70eaf60fa24d2cfda2eb8201ce7`. Follow [the pinned build and SDK instructions](https://github.com/de-novo/dui/blob/440c5c082a897726f3939678f0b8b7c77e5a1689/.github/pr-evidence/compose-style-controls/registration/README.md#replay-from-the-checkout) there. Its replay verifies 92 Compose and 22 Android equivalences. To run just that publication's data audit from the root of that checkout, use the following commands.

```sh
test "$(git rev-parse HEAD)" = 440c5c082a897726f3939678f0b8b7c77e5a1689
node .github/pr-evidence/compose-style-controls/registration/check.mjs
```
