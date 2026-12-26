# Android layout lengths

Layoutlib 17.1.1 (Android 17, light device theme, en-US) inflated [27 XML layouts](source/res/layout) in an ordinary clipping FrameLayout. Each alternate changes one attribute and each omission removes it. The stroke pairs share a drawable template and have separate copies for each modification. The [host](../../../scripts/platforms/android-host/src/dui/host/LengthWindows.java) records the [geometry](geometry.txt) in physical pixels as left, top, width, height, scrollX and scrollY. At both 390×844 and 1440×920, each at 1× and 2×, all originals also match the retained Android host crops, including the 8 dp margins.

[SDK windows](source/sdk) and [GPUI windows](dui) are complete and unscaled. In the [direct comparison](direct.json), direct and measured count different RGBA pixels for original, alternate and omitted input. Deleted compares raw model removal with SDK omission. Changed counts SDK differences between original and alternate, original and omitted, then alternate and omitted. A renderer report blocks proof even when pixels agree.

## Verified offsets

The horizontal layout requests 27 dp, 12 dp and omission. The vertical layout requests 41 dp, 16 dp and omission. Both have a 120×84 dp scrollport. The converter reads the layout and drawable XML. The host file uses the Android native language marker, Kotlin, to select native text metrics. The only added font context is a separate model control using Droid Sans Fallback at 16 px locally and 18 px at the root for non-text layouts. All original, alternate and omitted offset pictures remain exact with that context. The SDK does not consume metric units.

The [replay](scores.json) measures ch, ex, cap, ic and lh on the resolved local and root fonts. Percent uses the corresponding scrollport dimension, checked against the actual box. Across both offsets, 176 unit substitutions and 176 deletions preserve pixels, boxes, text and font measurements. All 32 missing-face and missing-glyph controls reject measurement. The [findings](findings.json) preserve all 22 offset results.

## Fading edges

Use the renderer from `75fee909669f645f8dc919f7e89bcdfcecec45ef` with this proof update. The 24 dp and 18 dp fades and omission match exactly in both font contexts. Deleting the length restores the 12 dp default. Eighty substitutions and 80 deletions preserve pixels, boxes, text and font measurements across the ten local and root metric units. These ten findings are additional to the 22 offset findings. The SDK receives only Android dimensions.

The [48 negative controls](negative-controls.tsv) include 16 fade controls. All reject the requested unavailable face or glyph. On each of four missing local face runs the nested View also reports that it cannot resolve font extent padding. The Android check requires that exact symptom for those four cases alone and rejects any extra issue. All eligible pictures still pass the shared readiness check. The SDK source files, 24 offset pictures, offset comparison rows, offset unit scores and offset findings are unchanged.

## Open controls

Square strokes match both amounts of each property and XML omission. Removing one model declaration still differs from Android's zero gap or solid stroke. Rounded outlines retain differences. Left scrollbar thickness matches at 10, 6 and the default 4 dp, but enabled bars still report runtime position and fading. The SDK label does not distinguish the original 7 sp auto-size step from omission, and GPUI text differs. These groups supply no findings.

## Replay

Use JDK 21, the repository layoutlib setup, native-map WebAssembly, expand_controls and draw-models. From the repository root run `node adapters/render-gpui/scripts/android-lengths/host.mts target/android-length-capture` with a fresh destination. Then run `node adapters/render-gpui/scripts/android-lengths/check.mts --host-data target/android-length-capture --out target/android-length-proof --proofs FILE` with FILE pointing to a copy of the platform ledger. Omitting --host-data replays the pinned inputs. The [input fingerprints](../../../rules/controls/measured/android-lengths.v1.json) cover all XML and SDK windows.
