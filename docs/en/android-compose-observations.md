English | [简体中文](../zh-CN/android-compose-observations.md) | [한국어](../ko/android-compose-observations.md)

# Android Compose · What the stored frames show

[Compose](android-compose.md) · [Host inputs](android-compose-host.md) · [Model](mobile-model.md) · [Visual priority](roadmap.md#visual-priority)

**Start with the bullet gap.** In `cases.tsv`, rows 4 and 50 both say `style.bullets_default`. The first is a regular case. The second is a separate control with retained light images. In `groups.tsv` row 2, keep the diameter at 0.25 em and compare rows 50, 56 and 60. Only the padding changes, from 0.25 em to 0.5 em and to 0. Compare the marker edges and both text origins. The outer frame is unchanged across these 3 controls at each scale.

[`cases.tsv`](../evidence/android/compose-observations/cases.tsv) · [`nodes.tsv`](../evidence/android/compose-observations/nodes.tsv) · [`facts.tsv`](../evidence/android/compose-observations/facts.tsv) · [`theme.tsv`](../evidence/android/compose-observations/theme.tsv) · [`groups.tsv`](../evidence/android/compose-observations/groups.tsv)

## Which facts came from the host?

[dui `7b37090318ef917400ed11a9585b4f8324a834e1`](https://github.com/de-novo/dui/commit/7b37090318ef917400ed11a9585b4f8324a834e1) · [`dui.tsv`](../evidence/android/compose-observations/dui.tsv) · [ComposeCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/ComposePage.kt#L57-L65) · [LengthCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/LengthCases.kt#L28-L78) · [StyleCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/StyleCases.kt#L47-L55) · [TextCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/TextCases.kt#L19-L49) · [LightCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/LightCases.kt#L59-L98)

The [catalog](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/rules/controls/measured/compose-styles.v1.json) has 48 cases. The [control file](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/native/facts-0.json) has 39. Only `style.bullets_default` and `style.text_background_border` overlap. Their fields agree except for `scenes`. Keep both records per ID. Both files name Android 17, SDK 37.2, build `CLR4.261002.059`, with a 411 × 891 host. This [class path](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/android-host/compose.txt#L10-L23) uses Compose 1.14.0-alpha01. Recheck the project’s actual dependencies.

| Field | Catalog | Controls | How to interpret it |
| --- | --- | --- | --- |
| `tree` | 131 / 362 | 144 / 451 | Nodes and facts supplied alongside each composable. Compare the arguments and child order with model output. These counts describe authored inputs. |
| `parts` | 3 / 0 | 3 / 0 | Each case records `Room` → `ComposeView` → `AndroidComposeView` at the same bounds, with 0 labels. Observe internal positions, semantics and actions separately. |
| `states` | 1 | 0 | Only the caret requests `focused`. Verify actual focus, selection and keyboard effects. An empty list leaves other states open. |
| `scenes` | 96 | 78 | Light and dark entries have empty color lists. The catalog has empty `measured` objects. Controls omit the field. All 34 theme keys differ between schemes, identically in both files. A theme lookup does not locate a painted pixel. |
| `frame1x` | 11 | 30 | The [host](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/android-host/src/dui/host/Host.java#L58-L111) stores the first 2× frame in dp and a differing 1× size when found. There is one slot per ID. Neither field provides a separate rectangle per theme. |

## Read a crop and a comparison together

[`images.tsv`](../evidence/android/compose-observations/images.tsv) · [`originals.tsv`](../evidence/android/compose-observations/originals.tsv) · [`fonts.tsv`](../evidence/android/compose-observations/fonts.tsv) · [`comparisons.tsv`](../evidence/android/compose-observations/comparisons.tsv) · [Case.java](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/android-host/src/dui/host/Case.java#L79-L85) · [Compare](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/compare.mjs#L46-L81) · [Limits](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/adapters/render-gpui/scripts/compare-platform-pictures.mjs#L782-L784) · [Verdict](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/adapters/render-gpui/scripts/compare-platform-pictures.mjs#L645-L655)

The 78 light Android PNGs are control crops. Select `frame1x` when present at 1×, otherwise use `geometry.frame`. Add 8 dp on each edge, then multiply by scale. All 78 encoded sizes match. Case 50 gives 102 × 68 and 206 × 136 pixels. The original manifest lists 16 hashes for the 2 shared IDs. Only 4 files match by name and digest here. The other 12 lack bytes in this evidence set. Only 1 of 3 declared fonts is available for a byte comparison here.

The comparison reuses each crop at 390 × 844 and 1440 × 920. Only GPUI changes viewport. Of 156 comparisons, 124 report 0 marks and 24 report 1–3 with `equal`. The default limit for counted differences is 8. The comparator has separate text rules and may lower the verdict. The other 8 report `near`. The retained 12 full GPUI images cover just cases 50, 51 and 76. No new pixel comparison ran here.

**Follow case 66.** With the fixture font and a 7 dp start spread, the stored height is 72 dp at 1× and 100 dp at 2×. Images 34 and 35 are 182 × 88 and 364 × 232. Comparison lines 26, 65, 104 and 143 repeat 9 and 27 marks at both widths. Check line breaks before attributing a change to padding. The other misses are 24 marks on the device font at the start and 19 on the fixture font at the top, both at 2×.

## Follow a value into the evidence ledger

[`opportunities.tsv`](../evidence/android/compose-observations/opportunities.tsv) · [`failures.tsv`](../evidence/android/compose-observations/failures.tsv) · [`replay.tsv`](../evidence/android/compose-observations/replay.tsv) · [`forms.tsv`](../evidence/android/compose-observations/forms.tsv) · [`clamp.tsv`](../evidence/android/compose-observations/clamp.tsv) · [`ledger.tsv`](../evidence/android/compose-observations/ledger.tsv) · [Series](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/controls.mjs#L141-L156) · [Replay](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/results/replay.json) · [GPUI](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/rules/render/gpui.json)

Each of 17 groups compares the initial value with an alternate and with 0. Removing just the listed arguments leaves the same authored tree within each group. At 2 sizes and 2 scales there are 68 attempts. The stored report has 48 scores and 20 group failures. These comprise 8 near results, 10 natural line mismatches and 2 changes below the visibility requirement. The 43 other failures concern individual forms. Of those, 6 belong to cells completed in a different series. Keep both outcomes.

The 417 recorded rows cover 101 forms. Only 92 have all 4 combinations within one series. These consist of 32 marker gaps, 20 diameters and 10 for each of 4 spread edges. All spread results use the single word at 20 sp and 5 dp as the alternate. The results leave 9 partial forms and 5 without a successful row. For `listMarkerSize` with `vw`, lines 154, 235, 334 and 370 span 2 different series and miss 390 × 844 at 1×. For `clamp`, check the separate 48 unequal operand trials across 8 sets before accepting a branch.

In the [ledger](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/adapters/render-gpui/fixtures/platform-verdicts.json), 190 dark entries name 24 catalog cases. There are 30 direct entries, 150 equivalences and 10 without a visible effect. The separate 92 light entries are equivalences. Check `fixture` for the source of the GPUI column. For `lineHeightMode`, `inherit` and `token` point to Android layouts. For `fontSynthesisStyle` and `fontSynthesisWeight`, `auto` has a different source despite no effect in this Compose check. Keep the 14 incomplete expressions at their recorded status.

## Screen comparisons still to run

Use the row numbers in `cases.tsv`. Hold content, width, direction and fonts fixed first. Repeat after one theme switch and one font scale change separately. Keep the original app state and the action that led to each frame.

| ID | Rows | Change and independent check |
| --- | --- | --- |
| CO01 | 48–49 | [Text motion](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/style/TextMotion) · At 2× compare widths 68 and 67 dp. At 1× the static width is 66. Check advances, baseline and pixel snapping while moving the text. |
| CO02 | 29–40 | At 14 sp compare trim on and off across all 4 modes. With `Tight` the recorded heights are 58 and 63 dp. At 23 sp only the untrimmed cases exist. Check each line around the larger span. |
| CO03 | 8–11 | Request italic weight 900 with one upright font. All 4 synthesis choices record 83.5 × 30 dp at 2×. Compare the resolved face and ink before inferring weight or slant. |
| CO04 | 6 | [Caret](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/StyleCases.kt#L164-L180) · Blinking is disabled and focus requested on launch. Compare a fresh unfocused field, tap, selection, loss of focus and restoration. Check the visible caret against `caretColor` and the accessibility focus separately. |
| CO05 | 7 | [FlowRow](https://developer.android.com/develop/ui/compose/layouts/flow) · At 120 dp the 5 items with a cap of 2 suggest 3 rows. Verify child positions. Lower width from 44 to 43 dp to isolate wrapping of the first pair. |
| CO06 | 41 | For 30% corners on 90 × 40 dp, test the 12 dp short-side prediction. Swap the dimensions and compare the contour with the clip and hit region. |
| CO07 | 2–3 | Both blur cases record 96 × 76 dp. They change axis and end radii together. Match the radii first, then vary direction and crop separately. |
| CO08 | 12–28 | All 17 lighting frames are 90 × 50 dp. Hold the point source and surface fixed when comparing blends. Then isolate relief and material, measuring highlights and shadows separately. |
| CO09 | 4–5, 50–61 | [Bullet](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/Bullet) · Rows 4 and 5 change gap and diameter together. Use the control triples to isolate them. Compare a zero gap with a zero diameter and an omitted property. |
| CO10 | 42–47, 62–88 | Compare single and wrapped text with a border. The inputs use `left` and `right`, the cells use `Start` and `End`. Reverse direction and verify the painted sides before generalizing that mapping. |

## Reading the tables

Row and line references count the header as 1. Index columns start at 0. `file` names Kotlin files in [the host](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/ComposePage.kt). `arguments` retains nested units. `textLength` and `valueLength` count Unicode code points. Image paths start at [the capture folder](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/README.md). In `replay.tsv`, multiply a length by `basis` for logical pixels. The initial `clamp` expressions set all operands to the same amount. The separate trials use unequal values. A dash means missing or inapplicable. An absent 1× override does not supply another capture.

For a real app, collect [semantics](https://developer.android.com/develop/ui/compose/testing/semantics) and [synchronized frames](https://developer.android.com/develop/ui/compose/testing/synchronization) independently. Check the selected state, model values, shared layout and both viewer outputs against the original and changed screen. Record missing conversions and drawing limits separately. This review used only existing files and leaves app execution, independent screen comparison and regression unverified.
