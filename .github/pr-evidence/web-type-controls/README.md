# Capitals, synthesis and palette controls

The inputs are CSS declarations from a built stylesheet, the model's typed keyword and feature values, and three project fonts. The [font descriptions](../../../adapters/render-web/fixtures/cell-fonts/NOTICE) document their outlines. DuiCellCaps has small capital substitutions for lower and upper case. DuiCellBoxes has neither. DuiCellPalette draws each letter in two colors using a default, light or dark palette. The box shapes in the captures make changes to glyph size and advances visible.

## Recorded run

The replay on 2026-12-26 from 15:46:37 to 15:50:02 UTC used `146d738e8` on the frozen Catalyst and Android base `f9f46b186`, Chrome for Testing 161.0.8219.4 and DPR 1. At 390×844 and 1440×920, each of the 23 candidate pictures scored zero differing pixels under the ordinary comparison. All 23 broader fixtures passed. Of the 88 additional shaping cases per size, 86 matched. The two failures are described below. Each wrong-value and winner-removal control differed by at least 176 pixels in Chrome and 216 in GPUI.

Six of the 23 candidate cells already had native proof. The column keeps those six Compose proofs under their original host and requires the Web picture to pass as well. The [integration check](integration.mjs) compares the combined data with `ba5f2c7c9376532d429802571959d034e366b20f`. The 23 Web gains add 17 GPUI cells, bringing the count from 7,540 to 7,557 of 8,941. It checks the entire matrix including warnings and all 2,452 host findings with their 211 series. These include the 2,397 earlier findings, 20 attributed-text findings and 35 [detached custom offsets](../apple-arrows/README.md). The offset group has one directly set application triangle and 34 equivalent forms. All 35 retain all four views. The replay runs the offscreen Catalyst check on the combined renderer. The nine distinct compiled CSS inputs in the table include the shared reset and shorthand inputs. They are counted separately from pictures.

| Frame | 390×844 | 1440×920 |
| --- | --- | --- |
| Direct Chrome | [Capture](source/390-after.png) · [Clip](source/390.mp4) | [Capture](source/1440-after.png) · [Clip](source/1440.mp4) |
| Chrome model | [Capture](chrome/390-after.png) · [Clip](chrome/390.mp4) | [Capture](chrome/1440-after.png) · [Clip](chrome/1440.mp4) |
| GPUI model | [Capture](dui/390-after.png) · [Clip](dui/390.mp4) | [Capture](dui/1440-after.png) · [Clip](dui/1440.mp4) |
| Palette | [Chrome](chrome/390-palette.png) · [GPUI](dui/390-palette.png) | [Chrome](chrome/1440-palette.png) · [GPUI](dui/1440-palette.png) |
| Combining accent failure | [Chrome](chrome/390-accent.png) · [GPUI](dui/390-accent.png) | [Chrome](chrome/1440-accent.png) · [GPUI](dui/1440-accent.png) |
| Second accent failure | [Chrome](chrome/390-accent-all.png) · [GPUI](dui/390-accent-all.png) | [Chrome](chrome/1440-accent-all.png) · [GPUI](dui/1440-accent-all.png) |
| GPUI parent, same all-small-caps model | [Capture](parent/390-after.png) | [Capture](parent/1440-after.png) |
| Synthetic weight | [Chrome](chrome/390-weight.png) · [Parent](parent/390-weight.png) · [GPUI](dui/390-weight.png) | [Chrome](chrome/1440-weight.png) · [Parent](parent/1440-weight.png) · [GPUI](dui/1440-weight.png) |

## Raw pixels

[Inspect magnified originals](compare.html) alongside the [scanlines](geometry.tsv), [unfiltered counts](rgb.tsv) and [same-model comparison](before-after.tsv). Bounds exclude the right and bottom coordinates. Each RGB count includes every coordinate for which any channel differs by more than 2. The percentage divides by the full frame size. The ordinary comparison still uses its original threshold and neighborhood.

At each width the parent failed four caps pictures, totaling 1,888 ordinary differing pixels. The parent had 8,726 coordinates over RGB tolerance 2 across 23 pictures. The first isolated run had 6,802 and this integration has 5,437. None of the 23 pairs match byte for byte. Each parent and current model has the same SHA-256. The older before and omitted clip frames show declaration controls, distinct from the parent build.

The palette face has two layers per letter and an inked space with no layers. Treating the whole face as color images painted 63 space pixels black instead of the requested `#111111`. GPUI now uses the actual layered glyphs of the prepared face. It applies the quarter-pixel tie correction only to monochrome text. This also removes a one-pixel displacement after the 7.5px advance. Each of the two solid layer colors retains its 588 pixels. Each palette comparison now has 47 coordinates over tolerance 2, down from 320. The remaining difference is confined to the antialiased space outline. The ink bounds changed from [1,79) × [10,32) to [1,78) × [10,32). Chrome starts at y=11. The solid ink count is 63 in GPUI and 84 in Chrome.

For synthetic weight at 90px, the parent and current pictures are identical. Chrome and GPUI both cover [3,105) × [8,91) with a 108px text advance. GPUI expands the outline by half of the modeled stroke width on each side, or 90/64 px at this size, before rasterization. At y=16 its first left edge transitions from `#aeaeae` to solid ink, while Chrome has `#ececec` then `#6c6c6c` before solid ink. GPUI gives 7,452 solid pixels against Chrome's 7,128 and 840 coordinates differ by more than 2, peaking at 176. With synthesis disabled both have 6,636 solid pixels. The synthetic edge remains an approximation. Outside weight auto and the palettes, the largest channel difference in the candidate set is 9. The replay preserves this difference without adjusting the outline thickness for the test.

## Replay

Use a clean checkout including the parent history, Node 26, locked dependencies and Chrome for Testing 161.0.8219.4 on macOS. Set `DUI_CHROME` if the executable is outside the default Playwright cache. The optional second argument is the pinned typed parent archive, a `draw-models` executable built at `f9f46b186` or the saved parent capture directory containing `models`, `390/dui` and `1440/dui`. With it, the command also checks both builds on the same inputs. The renderer reads only the model. For the combined run the typography images are still from `f9f46b186`. The later detached-offset base supplies the ledger comparison. The replay checks the original typed input bytes for every candidate at both sizes and compares the measurements with the recorded hashes.

Set `PARENT_ARCHIVE` to the saved `caps-strict.tgz` archive. The script checks its SHA-256 before extraction, `2f132cddbf4b83d133ab32151b8fa95581146317b9cf0df8987c0af65edf5d68`. To reproduce without that archive, pass the original parent's executable instead. The combined check also requires the native-map WebAssembly target and the Mac Catalyst SDK.

```sh
bash .github/pr-evidence/web-type-controls/verify.sh "$(mktemp -d)/proof" "$PARENT_ARCHIVE"
```

The [direct browser measurements](source.tsv) are independent of the fixture generator. Each row has a baseline on the parent, an applied value, an alternate and a removal. The full frame must return to its starting pixels. Groups 0–3 cross font coverage with synthesis permission. Groups 4 and 5 test position, style, weight and low-level feature tags. Groups 6 and 7 compare near aliases on identical text. Group 8 measures wrapping at 104px. Group 9 checks explicit feature suppression and the initial position syntax. Group 10 contrasts a color face with a monochrome one. Group 11 repeats the same weight request at eight sizes. At 30px, the two letters differed at 308 coordinates but scored zero under the normal comparison. At 90px, 176 pixels exceeded that tolerance, so the weight cells use the larger sample.

The [input mapping](inputs.tsv) reads the effective Chrome inputs generated by the compiled stylesheet mapping and lists the measured forms once per property across both viewports. Several properties share the same shorthand. The position property retains its shorthand and reset inputs even though the reference browser rejects the longhand. A low-level feature tag does not create a caps keyword winner.

The [cell measurements](cells.tsv) compare each winner with the previous declaration left in force, an explicit wrong value and removal of both local declarations. That last control exposes an inherited or initial value, so it can agree with an explicit reset. Each wrong value and each removal of just the winner must exceed eight differing pixels in each renderer. In this declaration table the RGB count measures exact changes. The separate raw comparison table reports the tolerance-2 counts and percentages. The score uses the [ordinary comparison](../../../adapters/render-gpui/scripts/compare-chrome-pictures.mjs) with color tolerance 24 and the default eight-pixel limit. Only the unmodified generated cell models enter the picture ledger. The [additional controls](controls.tsv) exercise interactions and existing picture fixtures separately.

## Limits

Chrome rejects both tested synthesis-position values and the style value `oblique-only`. Subscript and superscript requests alone changed no pixels in these faces. Titling capitals had no effect. Petite and all-petite requests matched their corresponding small capitals. They stay unverified. With synthesis disabled, the available face rendered a unicase request like small capitals. The ordinary unicase fixture uses automatic synthesis and distinguishes both ordinary and small capitals. Low-level feature settings alone never authorize synthetic outlines.

The initial e plus combining acute in the caps face crosses into a fallback font. Chrome draws a reduced accented capital and GPUI draws an accented lowercase glyph in both the small and all-small cases. Both failed by 55 pixels in a 13×21 area at (0, 11) at each viewport. The synthetic-only face does not show this discrepancy. The controls keep the complete input and the comparison's diagnostic. No combining-mark picture is added to the ledger.

Loading a font can clear GPUI’s reverse lookup while the platform still uses the previous ID for the same face with a different fallback list. The renderer retains verified layer membership within the same text system. The inherit control must still match every pixel after removing both declarations, including when mixed glyphs ran first.

The [mixed glyph controls](fallbacks.tsv) cross a prepared ASCII-only page face with Arial and Menlo. The 36px pair plus Arial's 22.4267578125px omega measures 58.4267578125px. Menlo gives 54.0615234375px. The unchanged image with a variation selector still reports the unsupported glyph. A combining mark and an unassigned scalar also retain the palette warning. In dark and light palettes, respectively, the unassigned U+0378 between the two letters differs from Chrome by 941 and 1,011 ordinary pixels. Adding the combining mark and omega gives 918 and 992. These four cases and the two accent failures account for all six differences among the 161 extra controls at each width. These diagnostic models stay outside the verdicts.

An installed-font control must retain the palette warning. The page-face check requires an exact prepared face choice for the characters, including the requested palette. An unknown, missing or installed fallback stays unverified.

The source frames show group 0. The paired reference and GPUI frames use the all-small-caps cell. The paired clips show the unchanged captures in order, with both declarations absent, the winner applied and the winner removed. To encode each three-frame sequence use `bash .github/pr-evidence/web-decoration-insets/clips.sh DIRECTORY` with its original PNGs.
