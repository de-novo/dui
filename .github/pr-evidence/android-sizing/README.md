# Android XML text sizes and stroke measurements

The Android 17 host uses layoutlib 17.1.1, the light device theme and en-US. [LengthWindows](../../../scripts/platforms/android-host/src/dui/host/LengthWindows.java) inflates XML inside a clipping FrameLayout with 8 dp margins. [TextSizes](../../../scripts/platforms/android-host/src/dui/host/TextSizes.java) reads the attached TextView after drawing. The four rejection tests supply the same XML attributes directly to the SDK constructor because the preview inflater catches exceptions and substitutes a placeholder. They check a zero minimum, an equal range and zero and negative steps.

[The inputs](../../../tools/check/examples/android-controls/resources.rs) vary one attribute at a time. The original text and dimensions come from the step, preset and stroke fixtures. The second preset array deliberately repeats a size and changes the order. Each of the original 99 cases runs at 390×844 and 1440×920, each at 1× and 2×.

## What the tables measure

- [effects.csv](effects.csv) reports all 396 original controls and 48 fixed-size controls. Width and height are logical pixels. SDK text sizes, lists, font metrics, advances and line positions are physical pixels. GPUI line positions are unsnapped. Both columns use the corrected layout engine. Before uses the recorded output of the XML adapter without density at `a97f3e627aa90d6e24ef82b386917558375949c9`. After supplies the known density to the current adapter, keeping all other inputs fixed. Matching model inputs share a draw. Pixel columns count exact RGBA differences across the full window. The two omission columns compare each picture to that renderer's own independently converted omission. Invalid inputs retain the SDK error.
- [steps.csv](steps.csv) covers each of the 33 step forms and the preset list's auto control for two source values and two widths. The original XML steps are 7 sp and 4 sp. The replay checks their physical sizes at each density before testing other forms. The em basis comes from the unfitted TextView with fitting disabled and must agree with the GPUI line. The rem basis is the document's explicit root size. No alternate face is supplied to the label. The SDK reference for auto is omission. Pixels compare with Android, model compares with the GPUI reference, deleted compares removal with Android omission and changed compares the model with its own deletion.
- [dashes.csv](dashes.csv) covers ten local and root units each for gap and length. Direct compares the rewrite to Android. Fallback compares the single-declaration deletion to a separate XML drawable with the regular parameter set explicitly. Omission compares that same deletion to the Android omission. Changed counts visible pixels in GPUI. RestoredDefault compares a separate override deletion to the converted omission where that declaration exists.

## Regression comparison

[comparison.csv](comparison.csv) keeps the original 220 text windows in one table. Original uses the saved pre-change draw in the 811befc35 experiment. The next column is the density proposal at that commit. Metrics only uses 451a57320 on 50bc68afc, which places the measured glyph bounds on device pixels and computes explicit size steps in length units. Final includes the natural line position and whole-pixel glyph placement. All 616 original SDK images and metric records were reproduced byte for byte before reuse. The reported pixel counts use strict channel equality.

[positions.csv](positions.csv) includes the new neutral labels at 19, 20.5, 21 and 24 sp, with font padding on, off and omitted. The SDK reports caret positions for each UTF-16 boundary, the line top, baseline, bottom, hinting, antialiasing and subpixel text flags. [paint-probes.csv](paint-probes.csv) contains five independent model variants measured on the intermediate build. All 268 text windows have subpixel text disabled in the SDK. The two 1× regressions illustrate why glyph advance rounding and glyph placement are separate.

At 24 px the SDK returned identical pictures and positions for the fixed and fitted labels. The fitted line started at 3.714 dp inside the box. Rounding this top down to the preceding device pixel shifted the glyphs up one row, even with the correct baseline of 26. The fitted face has a 22 px ascent. Giving its natural line a 4 px top keeps the same baseline and padded height. At 21 px the baseline was already on the correct row. Snapping each glyph after kerning changes its horizontal position independently of the measured advance.

[Mobile](media/390x844.mp4) and [desktop](media/1440x920.mp4) clips show the preset, 144 dp label and 132 dp step label. Each sequence uses the original, first density proposal, final GPUI and SDK pictures, in that order. The [mobile](media/390x844-2x-dui-device.png) and [desktop](media/1440x920-2x-dui-device.png) 2× pictures preserve the 41-device-pixel size.

## Results and limits

The original 220 windows went from 190 exact font sizes and 60 exact baselines to 220 of each. The first density proposal had 214 sizes and 64 baselines correct. Total differing pixels went from 253,678 to 226,210 to 179,026. All four earlier regressions improved at both widths. At 1× the preset went from 1,009 differing pixels to 700 and the device-step label from 857 to 766. No original window got worse against either archived baseline. No text window is pixel-exact.

Of the 48 additional neutral windows, 42 match the SDK font size. For the other six the SDK resolves an explicit 20.5 sp dimension to 21 px at 1×. The model preserves 20.5. The same declaration gives 41 physical pixels at 2× in both. A fixed 21 sp label at 2× can wrap beyond the first line. The attached SDK line count and first-line end remain in the table. These cases receive no coverage credit.

All 352 ordinary step rewrites reproduce the GPUI reference and the SDK size. Of 32 auto trials, 16 choose a different size from SDK omission. The 160 metric trials report a missing glyph or undeclared root face. All 160 dash length and gap rewrites match the direct SDK pictures, but deleting a lone model parameter differs from XML omission in all 160. The independent overlay restores the omitted gap in 80 cases. No measurements here register a support verdict.

## Before the Rust conversion

The [recorded inputs](../../../adapters/render-gpui/fixtures/android-sizing/before.json.gz) contain the XML and pre-migration model for each layout. They contain no pictures or SDK measurements. The old adapter omitted device sizing without density. The current one reports an unresolved input. [Replay](../../../tools/check/examples/android-controls/resources.rs) verifies the original model digest and the full set of XML resources before drawing either side with the current renderer.

To reproduce that archive, start in a checkout of `a97f3e627aa90d6e24ef82b386917558375949c9` with the locked dependencies installed. The uncompressed SHA-256 must be `36f111c38baf18bb5c48570f2848188eec5277ed9ec0dbc56d8d139cd4a29d02`.

```sh
set -eu
npm run build:native-map
work=$(mktemp -d)
node --input-type=module - "$work" <<'JS'
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { resources } from "./adapters/render-gpui/scripts/android-sizing/controls.mts";
import { inputs } from "./adapters/render-gpui/scripts/android-sizing/compare.mts";
const dir = process.argv[2];
resources(join(dir, "res"));
writeFileSync(join(dir, "before.json"), JSON.stringify([...await inputs(dir)]) + "\n");
JS
shasum -a 256 "$work/before.json"
gzip -nc "$work/before.json" > "$work/before.json.gz"
```

## Reproduction on the current revision

Use Node 26, JDK 21 and the locked dependencies. Run from the repository root on a Mac with JAVA_HOME set to the JDK. The optional host, expanded controls and offscreen renderer stay outside the default product path.

```sh
set -eu
work=$(mktemp -d)
g=adapters/render-gpui
export DUI_ANDROID_HOST="$work/layoutlib"
sh scripts/platforms/android-host/setup.sh "$DUI_ANDROID_HOST"
export DUI_DRAW_FONTS="$DUI_ANDROID_HOST/fonts" DUI_DRAW_FONT_UNITS=1 DUI_DRAW_BOXES=1
cp "$g/fonts/"*.ttf "$DUI_DRAW_FONTS/"
export CARGO_TARGET_DIR="$work/map"
cargo run --locked -q -p dui-check --example android-controls -- sizing-host "$work/fresh"
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls --target-dir "$PWD/target"
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir "$g/target" --bin draw-models
cargo test --locked -p dui-check --example android-controls
cargo test --locked -p dui-native-map --example native-map-tools android_proofs::sizing
cargo run --locked -q -p dui-check --example android-controls -- compare "$work/fresh"
cargo run --locked -q -p dui-check --example android-controls -- dashes "$work/fresh"
cargo run --locked -q -p dui-check --example android-controls -- steps "$work/fresh"
cargo run --locked -q -p dui-check --example android-controls -- tables "$work/fresh" "$work/tables"
for name in effects steps dashes
do
  cmp "$work/tables/$name.csv" ".github/pr-evidence/android-sizing/$name.csv"
done
```
