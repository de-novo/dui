# Android XML text sizes and stroke measurements

The Android 17 host uses layoutlib 17.1.1, the light device theme and en-US. [LengthWindows](../../../scripts/platforms/android-host/src/dui/host/LengthWindows.java) inflates XML inside a clipping FrameLayout with 8 dp margins. [TextSizes](../../../scripts/platforms/android-host/src/dui/host/TextSizes.java) reads the attached TextView after drawing. The four rejection tests supply the same XML attributes directly to the SDK constructor because the preview inflater catches exceptions and substitutes a placeholder. They check a zero minimum, an equal range and zero and negative steps.

[The inputs](../../../adapters/render-gpui/scripts/android-sizing/controls.mts) vary one attribute at a time. The original text and dimensions come from the step, preset and stroke fixtures. The second preset array deliberately repeats a size and changes the order. Each of the 99 cases runs at 390×844 and 1440×920, each at 1× and 2×.

## What the tables measure

- [effects.csv](effects.csv) reports all 396 controls. Width and height are logical pixels. SDK text sizes, lists, font metrics, advances and line positions are physical pixels. GPUI line positions are unsnapped. Before uses the XML adapter without density. After supplies the known density, keeping all other inputs fixed. Matching model inputs share a draw. Pixel columns count exact RGBA differences across the full window. The two omission columns compare each picture to that renderer's own independently converted omission. Invalid inputs retain the SDK error.
- [steps.csv](steps.csv) covers each of the 33 step forms and the preset list's auto control for two source values and two widths. The original XML steps are 7 sp and 4 sp. The replay checks their physical sizes at each density before testing other forms. The em basis comes from the unfitted TextView with fitting disabled and must agree with the GPUI line. The rem basis is the document's explicit root size. No alternate face is supplied to the label. The SDK reference for auto is omission. Pixels compare with Android, model compares with the GPUI reference, deleted compares removal with Android omission and changed compares the model with its own deletion.
- [dashes.csv](dashes.csv) covers ten local and root units each for gap and length. Direct compares the rewrite to Android. Fallback compares the single-declaration deletion to a separate XML drawable with the regular parameter set explicitly. Omission compares that same deletion to the Android omission. Changed counts visible pixels in GPUI. RestoredDefault compares a separate override deletion to the converted omission where that declaration exists.

## Size selection and pixels

Supplying density moves the exact selected-size count from **190 to 214 of 220**. The six remaining values are 19.999999999999996 or 39.99999999999999 for an SDK size of 20 or 40. They remain unequal in the count. At 2×, a 144 dp label chooses 41 physical pixels with a 1 px step or omission and 40 with a 2 px step or 1 dp. The converter also scales literal device-pixel bounds and font sizes. Calls without a supplied density keep their old behavior. Mixed resource lists, scaling accessibility text, and fractional screen densities are outside this comparison.

No text window matches Android pixel for pixel. Total differing pixels fell from 253,678 to 226,210. Two cases at 1× on both screens got worse. The [preset before](media/390x844-before-preset_132_omitted.png) measured 24.25 px, the [new result](media/390x844-dui-preset_132_omitted.png) and [Android](media/390x844-sdk-preset_132_omitted.png) both measure 24 px. Differences rose from 1,009 to 1,099. The ink spans rows 15–33 in the new result and 16–34 on Android, counting from zero. For the 144 dp label with no step, [before](media/390x844-before-device_144_omitted.png), [after](media/390x844-dui-device_144_omitted.png) and [Android](media/390x844-sdk-device_144_omitted.png) all cover x=9–150 and y=15–35. The number of differing pixels rose from 857 to 872.

All 352 rewrites of explicit steps with ordinary lengths or clamp preserve the GPUI image and select the SDK size. The 80 local metric trials lack the required glyph set in Roboto. The 80 root metric trials lack an explicit root family. The shared model's auto step tries quarter logical pixels. Four of 16 step auto controls and 12 of 16 preset auto controls choose a different size from SDK omission. No token or inheritance trials enter these counts.

[Phone clip](media/390x844.mp4) and [desktop clip](media/1440x920.mp4) show the GPUI captures at two frames per second. Each starts with 7 sp and 4 sp steps, then omission before and after. The two preset lists and their omission follow in the same order. The final six frames show both gap and length changes and omissions. [Phone at 2×](media/390x844-2x-dui-device.png) and [desktop at 2×](media/1440x920-2x-dui-device.png) show the one-device-pixel step.

## Stroke controls

The original 90×50 dp rectangle uses a 2 dp stroke. The 4 dp variant and a 91×68 dp rectangle keep the same independently edited dash and gap values. Both positive values, zero and omission agree with Android for the 2 dp stroke at both rectangle sizes. Some other patterns differ. Across 160 stroke controls 118 match Android exactly. Every one of the 324 repeated SDK captures and 420 repeated GPUI captures was byte-identical when the new rectangle was added.

The 90×50 dp control with a 7 dp dash and a 4 dp gap places the end of a period exactly at the first corner. Its four mismatched pixels at 1× fall at x=38 and 49 on rows 56 and 57. Moving the turns away from period boundaries on the 91×68 dp rectangle leaves two mismatched pixels at x=63 on rows 8 and 9 in the [GPUI result](media/390x844-dui-turn_gap_regular.png) compared with [Android](media/390x844-sdk-turn_gap_regular.png). Both errors are on straight edges. The 4 dp stroke with the original 7 dp dash and 3 dp gap differs at x=94 and 95 on row 11. A corner-only explanation cannot account for the results.

For the 91×68 dp rectangle, the separate model context uses Droid Sans Fallback at 16 px on the element and 18 px at the root. The renderer measures the units in that context and checks the requested face and glyphs. Android receives only the original dimensions and drawable. The regular parameter is measured separately using SDK drawables with a 6 dp dash or 4 dp gap at 1× and a 4 dp dash or 2 dp gap at 2×. The ordinary raw deletion retains one parameter. In Android XML, removing the width removes the dashed style, while omitting the gap yields an explicit zero gap in the converted model. Only the latter provides a model declaration to test as a separate default.

All 160 font-relative rewrites match their [gap](media/390x844-sdk-turn_gap_one.png) or [length](media/390x844-sdk-turn_dash_two.png) SDK picture exactly. Removing the rewrite alone never reproduces SDK omission. Gap deletions differ on 224 pixels at 1× and 544 at 2×. Length deletions differ on 204 and 1,056 pixels. The deleted picture always matches the GPUI image of the explicit regular parameter, which differs from Android on 120 of those 160 trials. All 80 separate gap overrides return exactly to Android omission when removed from the actual converted zero-gap base. None of the 32 missing-face and missing-glyph controls supplied a basis. These are measurements only. The registration and support matrix are unchanged.

## Verification

The combined run at `3b6698d294a9fd99cf4eeabba2dafb343cc9f11e` passed the three focused tests, 18 adjacent Android tests, workspace TypeScript, strict host TypeScript, formatting, lint and the row checks. Its direct and text-form results match the capture run at `c61797dc21e40fd6a6d3bd28c44d58b1e574a853` byte for byte. The only intervening code change retained the failed regular-parameter comparisons alongside the separate override measurements. Neither run changes the shared text painter.

## Reproduction

Use Node 26, JDK 21 and the locked dependencies. Run from the repository root on a Mac with JAVA_HOME set to the JDK. The optional host, expanded controls and offscreen renderer stay outside the default product path.

```sh
set -eu
work=$(mktemp -d)
g=adapters/render-gpui
r=$g/scripts/android-sizing
export DUI_ANDROID_HOST="$work/layoutlib"
sh scripts/platforms/android-host/setup.sh "$DUI_ANDROID_HOST"
export DUI_DRAW_FONTS="$DUI_ANDROID_HOST/fonts" DUI_DRAW_FONT_UNITS=1 DUI_DRAW_BOXES=1
cp "$g/fonts/"*.ttf "$DUI_DRAW_FONTS/"
node "$r/host.mts" "$work/fresh"
export CARGO_TARGET_DIR="$work/map"
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls --target-dir "$PWD/target"
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir "$g/target" --bin draw-models
node --test --test-concurrency=2 "$r"/*.test.mts scripts/platforms/android-sizing.test.mts
node "$r/compare.mts" "$work/fresh"
node "$r/replay.mts" "$work/fresh" dashes
node "$r/replay.mts" "$work/fresh" steps
node "$r/tables.mts" "$work/fresh" "$work/tables"
for name in effects steps dashes
do
  cmp "$work/tables/$name.csv" ".github/pr-evidence/android-sizing/$name.csv"
done
```
