# Style wrapper loss analysis

[English](../en/style-loss-causes.md) · [简体中文](../zh-CN/style-loss-causes.md) · [한국어](../ko/style-loss-causes.md)

## Open fixture: Android eager Grid

| Stage | Root cause and evidence | Impact | Next verification |
|---|---|---|---|
| Build before capture | Gradle resolved and applied AGP 9.1.1. The foundation-layout 1.13.0 AAR declares compile SDK 37.1. The Linux host had android-34 and failed during target lookup. | Zero paired frames at 390 or 1440. Pixel error is unknown. | Use Robolectric SDK 33 native Canvas on a host with compile SDK 37.1. Collect whole-frame repeats and sibling bounds at both widths. Emulator captures are deferred. |
| Meaning → View layout | Compose reads a row span of 2. Extraction retains it in the source residual. The lowered fields carry column spans, and the View drawer constructs a row spec of 1. | The authored row span cannot reach the View layout. Its pixel impact is unmeasured. | Preserve row and column spans separately per item. Compare an unchanged reference against a plan-only row-span mutation, with column span held fixed. |
| Fixture layout | The archived five-arm design coupled row span and explicit child height. The current nine-arm plan crosses spans of 1 and 2 with heights of one and two cells at a fixed column span. | A change in painted area alone cannot identify sibling placement. | At each height, verify the measured height of the spanning child, then compare the final sibling’s x/y and both repeated frames at each viewport. [Source controls](../../experiments/style-wrapper-round2/android-grid-source/plan.test.mjs) |
| Reference input | The archived plan reused lowered fields on both sides. The current fixture freezes the authored input before lowering and feeds only the View side the plan-only mutation. | Shared input could conceal a mapping error in the archived design. | Check the frozen source stays identical when only the View span changes. Its pixel check remains pending. [Plan generator](../../experiments/style-wrapper-round2/android-grid-source/plan.mjs) |
| Evidence and pixel scoring | The runner wrote its next plan and build log into the archived evidence directory. The scorer compared the shared rectangle of unequal bitmaps and added the absolute difference in their areas. | A failed rerun could replace the original blocker evidence. Different frame shapes with equal areas and identical overlapping pixels could score zero. | Write each attempt to a fresh directory and require every capture to match the requested viewport before counting pixels. [Runner](../../experiments/style-wrapper-round2/android-grid-source/run.sh) · [Scorer](../../experiments/style-wrapper-round2/android-grid-source/src/test/java/sh/dui/gridsource/Measure.kt) |

The earlier 972-pixel difference at each width came from LazyVerticalGrid. It does not measure this eager-grid fixture. [AAR requirements and failure](../../experiments/style-wrapper-round2/android-grid-source/evidence/blocker.json) · [Recorded plans](../../experiments/style-wrapper-round2/android-grid-source/evidence/plan.json) · [View drawer](../../experiments/style-wrapper-round2/android-grid-source/src/test/java/sh/dui/gridsource/ViewGrid.kt)


Each row identifies the earliest evidenced failure and its visible consequence. A whole-frame count can include several causes. A proposed cause needs an isolated intervention before assigning the full difference to it. Web counts use a maximum RGB-channel delta above 20. [Web measurements](../../experiments/wrapper-followup/web-measure/evidence/results.json) · [Extraction assertions](../../experiments/run39-rule-fixtures/evidence/results.json) · [Card reset and element handling](../../apps/canvas/src/features/model/modelDocument.ts)

| Fixture | Stage and cause | Evidence | Impact | Repair site or discriminating test |
|---|---|---|---|---|
| Web block flow | Semantic mapping → layout. Spacing discards the two authored adjacent block margins | The green box starts at y=20. Restoring 24px and 16px margins moves it to the reference y=44 | 3,200 pixels at both widths | Keep the declared edges until the layout engine collapses margins |
| Web flex | Semantic mapping → layout. Child flex basis, grow, shrink and parent alignment are dropped | At 390 the icon shrinks to 19px at x=371. Chrome draws 24px at x=366, y=7 | 386 / 4,557 pixels. The fixed crop reports 0 at 390 | Carry the child and parent fields independently and score the whole frame |
| Web scrolling | Semantic mapping → layout. A single axis loses the pair implied by the overflow shorthand and the port margin | The green content paints 80×90; restoring both axes and margin clips it to 80×36 | 4,320 pixels at both widths | Preserve both overflow policies and the authored margin |
| Web grid | Extraction lost fixed tracks and column span | v1 omitted span. Replay changed span width from 160 to the reference 108px | Zero thresholded differences after replay at both widths | Preserve tracks and item span with provenance |
| Web overlay | Extraction → layout. Physical parent margin unresolved | Parent x 0/28, child x 24/52, local offset 24 on both | Wrong containing-block origin moves both boxes | Preserve parent margin-left and retain child offsets |
| Web important | Extraction and style. Important values became unresolved | Stock nonblank count zero. Restoring priority and layer ordering recovered the background and four 18px paddings | Missing visible card paint | Store priority separately and resolve winning declaration |
| Web image.fit | Extraction and paint input failed independently | Missing fit; restored cover with blocked PNG decoded at 0×0. Allowing the same archive PNG decoded 32×24 | Mismatches 1,536→1,669→0 | Verify declaration preservation and archive decoding separately |
| Web fit discrimination | Fixture ambiguity. Two bands could hide cropping or stretching | A 16×16 source separated contain and scale-down. All 10 mode pairs separated on the three assets | 30/30 replays stayed within repeat variation. Minimum nonzero fit-box distance was 338 pixels | Keep source dimensions, off-centre marks, and the wrong-mode control with each fixture. [Mode matrix](../../experiments/style-wrapper-round2/fit/README.md) |
| Web text.run | Style → layout. The card resets paragraph margins | Both blocks measure 90×96 with 24px line height. Moving the card crop down 16px aligns its ink exactly at the measured threshold | 2,808 pixels differ in the unshifted frames | Restore paragraph margins on the drawn card and measure both viewports |
| Web control.edit | Semantic mapping → paint. Native input replaced by placeholder | Two values in model; renderer reports unresolved input | 1,332 mismatches; field appearance lost | Map inert field values and focus independently |
| Web control.action | Draw drops the disabled flag. Style also changes the button’s intrinsic size | The model and Chrome retain disabled. The card loses it and measures 55.28×25 versus 46.39×21. The enabled oracle twin retains the oracle size | 960 mismatches with two variables changed | Vary disabled and font inheritance independently |
| Web list.items | Style → layout. The card resets the top margin on the list | Chrome/card margin-top 16/0, padding-left 40/40 and height 42/42. A 16px translation leaves zero residual in the measured ink | 4,583 mismatches | Restore the UA margin. Test key identity separately across insertions |
| Web navigation.destination | Extraction loses the physical margin. Drawing also drops href | A 12px shift of the second-link region accounts for 622 of 623 differing pixels. Both destination values survive extraction | One thresholded boundary pixel remains unexplained. Route behavior needs a separate assertion | Preserve the margin and exercise navigation in an isolated target |
| Web style.default | Extraction → style. Initial display lost | Reference inline vs card block; revert sample block on both | 2,352 mismatches | Preserve initial and revert as distinct operations |
| Web length.resolve | Extraction → layout. Missing root context and unresolved vw | At 390, 4rem is 80/64px and 10vw is 39/200px; percent and em samples match | 2,832/1,152 mismatches at 390/1440 | Restore root font context and viewport lengths independently |
| Android overlay | Semantic mapping → paint. Missing per-parent child clipping | Both engines position child at (4,2); Compose paints 720px, default FrameLayout paints only 48px of overlap | 672 pixels lost, repeat variation zero | Map clipChildren on its owner and test a clipping ancestor |

Android used Robolectric native Canvas. The image trial compared policy variants using the same model, asset and viewport. [Android ink and geometry](../../experiments/wrapper-followup/android/README.md) · [Image control arms](../../experiments/wrapper-followup/image-recheck/results.json)

The retrospective pixel alignment and the source/DOM comparisons use the original PNGs. The seven product-card losses had no neutral replay in that run. [Source-level diagnostics and raw-pixel verification](../../experiments/style-wrapper-round2/web-ledger/README.md)

## Interventions on the same web fixtures

The following changes were applied separately to copies of the frozen card at 390 and 1440. The reference repeats had zero thresholded differences. An intervention can identify the source of a discrepancy before a reusable wrapper supports the relevant expression.

| Change | Stock → intervention at 390 / 1440 | Evidence that distinguishes the cause |
|---|---|---|
| Restore the UA paragraph margin | 2,808 → 0 / 2,808 → 0 | The inverse returned to 2,808. The paragraph moved down 16px. |
| Restore the UA list margin | 4,583 → 0 / 4,583 → 0 | The inverse returned to 4,583. Left padding stayed 40px. |
| Remove button font inheritance | 960 → 252 / 960 → 252 | The size matched at 46.39×21. The remaining pixels matched the enabled reference twin. |
| Replay the authored 12px right margin | 623 → 0 / 623 → 0 | The second link moved from x=43.78 to 55.78. The href still needs a behavioral check. |
| Replay `display:initial` | 2,352 → 0 / 2,352 → 0 | The used box changed from 80×16 block to 25.578×19 inline. |
| Restore root font and viewport width expression | 2,832 → 0 / 1,152 → 0 | Restoring the 20px root font alone left 2,576 / 896 pixels. The percentage and em controls stayed at 100 and 80px throughout. |

[Margins and control font](../../experiments/style-wrapper-round2/web-default-interventions/evidence/results.json) · [Defaulting and relative lengths](../../experiments/style-wrapper-round2/web-default-units/evidence/results.json)

## Android clipping and fixture attribution

The View replay placed the child at the correct coordinates in all clipping arms. In the nested case, Compose painted 640 child pixels. Changing only owned FrameLayout flags left 48 pixels, with 592 differences, at both widths. Disabling all ancestor clips painted all 720, including 80 outside the explicit ancestor. The positive inside-parent case alone cannot select a clipping policy.

The 16-row companion harness recorded neutral fields in the report but passed only operation names to the drawing function. Its fixtures establish reference images and expose differences between toolkit defaults. Those measurements alone cannot verify that changing a neutral field updates the View. The original SDK 33 capture used Robolectric native Canvas. [Clip and row evidence](../../experiments/style-wrapper-round2/android/README.md) · [Repeated and negative PNG counts](../../experiments/style-wrapper-round2/android-negative-results.json)

## Independent native captures

| Meaning | Stage and evidence | Impact | Repair site or next test |
|---|---|---|---|
| Android overlay | Paint. An external parent clips the owned stage to the stage frame. Changing the stage flag alone leaves 48 of 720 child pixels. | A viewport-sized host and a rectangular clip on the declared bounds owner recover all 672 missing pixels and preserve the explicit ancestor. The two host implementations both have max channel delta zero. | Keep the external root's clip. For an owned rectangle, clipping once around child traversal expresses the declared owner. Clipping each child produced the same result in the one-child cases. Opaque shapes remain unresolved. |
| macOS inline and text | Text placement. The LTR run and label align after a post-hoc 4pt vertical adjustment with the label also moved 2pt horizontally. | Raw LTR run 381 pixels and label 337 or 498 at either width. RTL still differs at 173 pixels after alignment. | Compare line origins, baselines and run direction independently before changing text metrics. |
| macOS image.fit | Offscreen paint. Manual traversal reverses the unflipped NSImageView vertically. | The same image placed with cacheDisplay recovers y=16 and all intrinsic-size pixels for CGImage, URL and bitmap representations. | Stretch sampling still differs by 12 pixels at both widths. Preserve the authored fit and correct the capture transform. |
| macOS modifier order | Style → layout. SwiftUI grows an outer decoration to 60×44. AppKit applies the last setter to the original 40×24 view. | 2,100 pixels for padding then background, 1,080 in reverse. | Lower ordered wrappers with their bounds when translating a decoration. |
| iOS image fit, list, navigation | Paint and native controls. Contain leaves 24 edge pixels above threshold; ordered list keys agree across insertion while row chrome differs. The navigation trace agrees but the SwiftUI destination has a white top band. | At 390/1440 contain differs by 24/24 and the pushed destination by 46,951/216,151. | Compare image sampling, native cell presentation, and bar/background bounds in separate interventions. Pixel equivalence of navigation depends on the captured chrome. |

[Android clip controls](../../experiments/style-wrapper-round2/android-clip-isolation/README.md) · [macOS input provenance and paired PNGs](../../experiments/style-wrapper-round2/macos/README.md) · [iOS traces and paired PNGs](../../experiments/style-wrapper-round2/ios/README.md)

The navigation intervention separated destination state from paint. The iOS reference measured a 62pt status inset and a 54pt bar, giving a 116pt white band. Its bottom inset added 4pt at 390 and 34pt at 1440. These bounds account for all 46,800 and 216,000 white reference pixels. Hiding only the bar removed 54 × viewport width. Painting the destination behind the safe area left a 436-pixel whole-frame difference. The registered destination, its arguments and the push trace stayed fixed. [Both widths and inverse controls](../../experiments/style-wrapper-round2/ios-navigation-cause/README.md)

[390px](../../experiments/style-wrapper-round2/web-layout-plates/evidence/plates/plate-layout.axis-390-x366.png) · [1440px](../../experiments/style-wrapper-round2/web-layout-plates/evidence/plates/plate-layout-axis-1440.png) · [JSON](../../experiments/style-wrapper-round2/web-layout-plates/evidence/results.json)

The web archive reader now locates unsupported winning declarations, selectors and conditions in their original named stylesheet. It distinguishes image dimensions held as ancillary platform geometry from dimensions with no drawing operation. These diagnostics leave the measured paint inputs intact. [PostCSS](../../experiments/wrapper-followup/web/source-sheets.test.mjs)

## Independent Android and Apple control inputs

| Meaning | Cause and evidence | Measured impact | Repair site |
|---|---|---|---|
| Android inline, axis and text | The two drawers consume the authored runs and spacing. Android View uses a ReplacementSpan and a TextView. In the geometry control the flex label measured 100×48 in Compose and 100×40 in View. A 90px text run measured 76 versus 79px tall. | Whole-frame differences are 24, 1,159 and 1,120 at each width. No intervention has yet isolated all the differing text pixels. | Align placeholder metrics and record line boxes before adjusting text paint. |
| Android editable field and action | Material TextField and EditText have the same 200×80 outer box and different decoration. A label-only plan edit changes the button while the source render is fixed. | Field 15,769 pixels, button 940. A plan-only value edit moves 171 pixels and a label edit moves 160. | Treat toolkit control decoration and minimum size separately from value, label and activation. |
| Android modifier order, inherited color and length | Reversing background and padding changes Compose by 2,448 pixels while the View setter order leaves the bitmap fixed. The unprovided local and the View theme background supply different defaults. The length fixture computes a width in code before applying dp. | Ordered baseline 0 with a demonstrated order loss, default 320, fixed-source length 0 with the parent dependency unverified. | Preserve ordered decoration bounds. Resolve the declared default and keep length dependencies explicit. |
| iOS control appearance | A fresh host produced identical value, placeholder and empty field images. Both fields resolved to a 17pt UITextField with identical insets. For a disabled button, changing only the UIKit construction from legacy to bordered reduced the difference from 1,710 to 325. The enabled variant rose from 1,879 to 2,509. | The original 167-pixel field gap remains host-specific. Real XCUITest taps fired once on each enabled construction and zero times on each disabled one. | Attribute paint to hosting and configuration. Record activation through real interaction separately. |
| macOS button | A 41.5pt SwiftUI button and 42pt NSButton paint 222 dark glyph pixels each. The registered AppKit label can change while the SwiftUI bitmap stays fixed. | 230 pixels for enabled and 151 for disabled, at each width. The earlier counter-only capture had zero label ink. | Preserve the label and activation fields. Treat bezel size and glyph placement as native paint. |

[Android source and plan](../../experiments/style-wrapper-round2/android-field-independent/README.md) · [iOS controls](../../experiments/style-wrapper-round2/ios-control-causes/README.md) · [macOS label](../../experiments/style-wrapper-round2/macos-button-label/README.md)
