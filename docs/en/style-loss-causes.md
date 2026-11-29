# Style wrapper loss analysis

[English](../en/style-loss-causes.md) · [简体中文](../zh-CN/style-loss-causes.md) · [한국어](../ko/style-loss-causes.md)

## Android eager Grid on the M1

| Stage | Root cause and evidence | Impact | Verified intervention |
|---|---|---|---|
| Semantic mapping → View layout | Compose reserves two rows for the first item. The registry keeps `rowSpan: 2` in the source residual and omits it from the View plan. GridLayout consequently reserves one row. | With all three marks held at 54×18 px, the final sibling starts at (62, 26) in Compose and (8, 26) in View. Two disjoint 54×18 rectangles account for all 1,944 differing pixels at each width. | Preserving the per-item row span in the experimental plan puts the sibling at (62, 26). The difference falls to zero at both widths, with the Compose frame fixed. |
| Layout controls | Varying only row span at fixed child heights of 18 and 36 px moves the Compose sibling by (+54, 0) and (+54, −18) respectively. The baseline View sibling stays in place. | Each height produces a 1,944-pixel loss. The repair restores both. | Independently varying column span at fixed mark widths gives zero differences for both column controls at both widths. |
| Capture and build | The earlier Linux build stopped at SDK lookup with only android-34 installed. The M1 used its installed compile SDK 37.1, JDK 17, Gradle 9.3.1 and AGP 9.1.1. | Robolectric SDK 33 native Canvas produced 104 full-frame PNGs across 13 conditions, two viewports, two toolkits and two draws. All repeats matched exactly. | The eager Compose Grid and Android View drew independently at mdpi. A second Gradle run reproduced all 104 PNG hashes. Emulator capture remains deferred. |

[M1 host](../../experiments/style-wrapper-round2/android-grid-source/evidence/host.txt) · [Full-frame counts](../../experiments/style-wrapper-round2/android-grid-source/evidence/results.json) · [Column controls](../../experiments/style-wrapper-round2/android-grid-source/evidence/column-placement.json) · [390 comparison](../../experiments/style-wrapper-round2/android-grid-source/evidence/plate-paired-390.png) · [1440 comparison](../../experiments/style-wrapper-round2/android-grid-source/evidence/plate-paired-1440.png) · [Earlier Linux build](../../experiments/style-wrapper-round2/android-grid-source/evidence/linux-sdk34/gradle.txt)

## Loss diagnoses for the published v1 fixtures

The counts below refer to the candidates scored in the checklist at 390 and 1440. The stock-card and intervention measurements later in this document use different inputs.

| Platform and meaning | 390 / 1440 | Cause, control and remaining uncertainty |
|---|---|---|
| Web `flow.block` | 3200/3200 | Mapping discards the two adjoining margins. Preserving both lets Chrome collapse them to 24px and restores the frame. [Evidence](../../experiments/style-wrapper-round2/web-layout-plates/README.md) |
| Web `layout.axis` | 386/4557 | Flex basis, grow, shrink and alignment are lost. Replaying them restores both full frames. The 390px crop excludes the icon. [Evidence](../../experiments/style-wrapper-round2/web-layout-plates/README.md) |
| Web `scroll.axis` | 4320/4320 | The port loses two-axis overflow and its 8px margin. Clipping alone leaves 1,280 pixels. Restoring both gives zero. [Evidence](../../experiments/style-wrapper-round2/web-layout-losses/README.md) |
| Web `control.action` | 836/836 | The registered button preserves disabled. The card still inherits its font and measures 55.28×25px. The isolated UA-font, disabled arm matches the 46.39×21px reference. [Evidence](../../experiments/style-wrapper-round2/web-registered-actions/README.md) |
| Web `navigation.destination` | 623/623 | The planner rejects the element selector and drops the 12px right margin. Replaying that margin restores every pixel. Adding href alone moves zero pixels. Local dispatch follows the stored destination. [Evidence](../../experiments/style-wrapper-round2/web-registered-actions/README.md) |
| Web `length.resolve` | 0/0 | The CSS replay looks correct while its em fact names the containing block. Independent controls distinguish the element font for width from the parent font for font-size. [Evidence](../../experiments/style-wrapper-round2/web-length-bases/native-reference/README.md) |
| iOS `flow.inline` | 3145/3145 | The RTL label aligns right while the concatenated SwiftUI text stays left. Translating the ink 129px still leaves 2,567 differing pixels. [Evidence](../../experiments/style-wrapper-round2/ios-inline/README.md) |
| iOS `text.run` | 778/778 | The wrapped text has three ink bands and 2,367 ink pixels on each side. Glyph pixels differ within that layout. The single-word control matches. The raster or shaping contribution remains unresolved. [Evidence](../../experiments/style-wrapper-round2/ios/README.md) |
| Android `navigation.destination` | 224/224 | The archive route reaches the correct destination. Compose paints the 16px mark before offset. The View uses 4px margins on both axes. The other route aligns the marks and matches. [Evidence](../../experiments/style-wrapper-round2/android-list-nav-independent/README.md) |
| macOS `control.edit` | 2465/2465 | Both editors accept the same edit and reject it when disabled. SwiftUI paints a rounded field and AppKit a square bezel. Inspect control chrome independently of the value. [Evidence](../../experiments/style-wrapper-round2/macos-hosted/README.md) |
| macOS `list.items` | 24440/24440 | Inserted row keys agree. AppKit row origins are 10pt below SwiftUI (10, 32, 54 versus 0, 22, 44). Preserve toolkit row insets when comparing paint. [Evidence](../../experiments/style-wrapper-round2/macos-hosted/README.md) |
| macOS `navigation.destination` | 59052/59052 | Selection and detail color agree. Sidebar chrome differs and only SwiftUI paints the argument mark. The measurement does not apportion the count between them. [Evidence](../../experiments/style-wrapper-round2/macos-hosted/README.md) |

## Earlier fixture measurements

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
