# Compose marker and text background controls

The [capture](capture.mjs) uses the installed Android 17 layoutlib host (SDK 37.2, build CLR4.261002.059) with Jetpack Compose 1.14.0-alpha01. It calls [LengthCases](../../../scripts/platforms/compose-android-host/src/main/kotlin/LengthCases.kt) separately from the everyday host. The two device originals come directly from its regular catalog. Their recorded facts match the committed catalog and all 16 original PNGs match the prior SDK capture byte for byte, including the scenes outside this replay. [Hashes](sha256.json) cover those originals, the new facts, the light controls and the input fonts.

The SDK records a **tight control frame** on its 411×891 host. It did not capture a 1440×920 or 390×844 Android window. The stock comparator independently expands the model and draws it at both of those viewport sizes at 1× and 2×. Only its usual top-left crop is compared with the SDK frame. Full-window GPUI pixels, boxes, text and font reports must then match exactly between the direct and equivalent expressions of each amount.

[Combined registration and offline replay](registration/README.md) covers the two independent hosts, the additional unequal-operand clamp checks and the exact change to the shared ledger.

## Verified results

The guarded M5 replay at `f24df936bed181029bc366be157fd4190dad63b4` found **92 distinct additional forms** against the registry at `9230675e7`. [The candidate list](results/candidates.json) gives the independent SDK original, alternate and zero for each. [Stock verdicts](results/controls.tsv) cover 156 comparisons, with 38 of 39 equal at 1× and 36 of 39 equal at 2× at each width. [The replay record](results/replay.json) preserves successful trials and rejections. Partial trials contribute no additional cells.

| Property | Verified | Still open |
| --- | ---: | ---: |
| listMarkerGap | 32 | 1 |
| listMarkerSize | 20 | 13 |
| textBackgroundSpreadStart | 10 | 0 |
| textBackgroundSpreadTop | 10 | 0 |
| textBackgroundSpreadEnd | 10 | 0 |
| textBackgroundSpreadBottom | 10 | 0 |

The Android API takes explicit bullet dimensions and padding. Neither `auto` marker has a corresponding independent SDK control. Exact box comparisons rejected the remaining size forms `ch`, `ex`, `vw`, `svw`, `lvw`, `dvw`, `vmin`, `cqw`, `cqh`, `cqi`, `cqb` and `cqmin` on at least one run. The additional 6 px control did not clear the visible omission requirement at 1×. We retained the original ordering of that pair.

The multiline 7 dp start spread missed the stock mark limit with 24 marks on the device face at 2× and 9 and 27 on the fixture face at 1× and 2×. The fixture top spread had 19 marks at 2×. The fixed 28 sp line also failed the independent natural-line check. All four spread proofs come from the separately captured single-word cases.

The [native layer conversion](../../../crates/dui-native-map/src/drawing/layers.rs) emits a zero `overflowClipRadius` for a rectangular clip independent of external corner radii. That supplies no positive SDK alternate. No radius form is counted.

## Controls

* Both paragraphs use a 20 sp font and two independently varied bullet lengths. The gap and diameter each go from 0.25 em to 0.5 em and to zero. The zero-gap control locates the text edge. The two rows of native ink and GPUI marker boxes must independently recover the original 5 px and alternate 10 px measures. A separate diameter pair uses 0.3 em and 0.6 em (6 px and 12 px) with the same gap and zero-size control. Equivalent viewport fractions for 5 px and 10 px can differ by one floating-point step. That failure remains recorded even when the second pair passes.
* The annotated text has a border and a 3, 2, 3, 2 dp spread in start, top, end, bottom order. Each side changes alone to 7 dp and to zero. A separate set draws the same cases with the checked-in Droid Sans Fallback face. The additional single-word cases use a 20 sp face, a 26 sp line and a 5 dp alternate to separate the painted sides from other lines. They have their own SDK originals and zero controls.
* The converted and expanded models must contain exactly two targeted marker declarations or one spread declaration. Removing them must leave identical trees for all three SDK inputs. A fourth GPUI draw actually omits the property. Zero and omission have distinct roles, since dropping a marker length invokes the renderer default.
* Original, alternate and zero must all pass the repository comparator. A change or omission must affect more than eight pixels under the existing neighborhood difference at 24. Open, unresolved and unrenderable reports fail. Metric units require the measured face and glyphs on every target and the document root. No fallback metrics enter the results. The stock comparison frame has no declared font. A second GPUI draw binds only this empty outer frame to the fixture face and the document’s 13 px root size. Its full pixels, boxes, text and local target metrics must match the unmodified draw before its measured root units can be used.
* Each accepted expression must pass with both amounts at all four viewport and scale combinations. Partial runs of different pairs never combine into one pass. Host names are removed once when looking up prior global evidence, preserving spaces in values. This harness never writes the support ledger.

## Reproduce

Run from the repository root on the Mac with the installed Compose host fonts. The runner checks hashes and creates a new output directory. The checked-in pictures suffice for replay. Regeneration needs the pinned Android platform, libraries, Gradle and JDK 21 from the Compose host.

```sh
export DUI_DRAW_FONTS="$DUI_ANDROID_HOST/compose/drawn/fonts"
bash .github/pr-evidence/compose-style-controls/run.sh "$PWD/target/compose-lengths-new"
```

To regenerate separately, use an initialized private host directory with no existing `compose/drawn`. Keep its files separate from the retained SDK evidence.

```sh
npm run build:native-map
node .github/pr-evidence/compose-style-controls/capture.mjs --compose
node .github/pr-evidence/compose-style-controls/native-check.mjs "$DUI_ANDROID_HOST/compose/drawn"
```
