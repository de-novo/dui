# Style wrapper loss analysis

[English](../en/style-loss-causes.md) · [简体中文](../zh-CN/style-loss-causes.md) · [한국어](../ko/style-loss-causes.md)

Each row identifies the earliest evidenced failure and its visible consequence. A whole-frame count can include several causes. A proposed cause needs an isolated intervention before assigning the full difference to it. Web counts use a maximum RGB-channel delta above 20. [Web measurements](../../experiments/wrapper-followup/web-measure/evidence/results.json) · [Extraction assertions](../../experiments/run39-rule-fixtures/evidence/results.json) · [Card reset and element handling](../../apps/canvas/src/features/model/modelDocument.ts)

| Fixture | Stage and cause | Evidence | Impact | Repair site or discriminating test |
|---|---|---|---|---|
| Web grid | Extraction lost fixed tracks and column span | v1 omitted span. Replay changed span width from 160 to the reference 108px | Zero thresholded differences after replay at both widths | Preserve tracks and item span with provenance |
| Web overlay | Extraction → layout. Physical parent margin unresolved | Parent x 0/28, child x 24/52, local offset 24 on both | Wrong containing-block origin moves both boxes | Preserve parent margin-left and retain child offsets |
| Web important | Extraction and style. Important values became unresolved | Stock nonblank count zero. Restoring priority and layer ordering recovered the background and four 18px paddings | Missing visible card paint | Store priority separately and resolve winning declaration |
| Web image.fit | Extraction and paint input failed independently | Missing fit; restored cover with blocked PNG decoded at 0×0. Allowing the same archive PNG decoded 32×24 | Mismatches 1,536→1,669→0 | Verify declaration preservation and archive decoding separately |
| Web fit discrimination | Fixture ambiguity. Two bands could hide cropping or stretching | A 16×16 source separated contain and scale-down. All 10 mode pairs separated on the three assets | 30/30 replays stayed within repeat variation. Minimum nonzero fit-box distance was 338 pixels | Keep source dimensions, off-centre marks, and the wrong-mode control with each fixture. [Mode matrix](../../experiments/style-wrapper-round2/fit/README.md) |
| Web text.run | Style → layout. Card resets paragraph margin | Line height 24, width 90 and height 96 match; y changes from 16 to 0 | 2,808 mismatches. Shaping causation unestablished | Restore only paragraph margin and measure residual |
| Web control.edit | Semantic mapping → paint. Native input replaced by placeholder | Two values in model; renderer reports unresolved input | 1,332 mismatches; field appearance lost | Map inert field values and focus independently |
| Web control.action | Style → layout. Inherited button font is a candidate cause | Background matches; size 46.39×21 vs 55.28×25. Card sets button font inheritance | 960 mismatches | Toggle only inheritance and measure intrinsic box and residual |
| Web list.items | Style → layout. Top margin differs | Margin-top 16/0, padding-left 40/40 and height 42/42 | 4,583 mismatches; identity is a separate assertion | Restore UA margin and check keys across insertion |
| Web navigation.destination | Extraction. Physical right margin unresolved | First link position and color match. Both links report unresolved 12px margin | 623 mismatches; isolated margin contribution unknown | Measure second link x separately from navigation destination |
| Web style.default | Extraction → style. Initial display lost | Reference inline vs card block; revert sample block on both | 2,352 mismatches | Preserve initial and revert as distinct operations |
| Web length.resolve | Extraction → layout. Missing root context and unresolved vw | At 390, 4rem is 80/64px and 10vw is 39/200px; percent and em samples match | 2,832/1,152 mismatches at 390/1440 | Restore root font context and viewport lengths independently |
| Android overlay | Semantic mapping → paint. Missing per-parent child clipping | Both engines position child at (4,2); Compose paints 720px, default FrameLayout paints only 48px of overlap | 672 pixels lost, repeat variation zero | Map clipChildren on its owner and test a clipping ancestor |

Android used Robolectric native Canvas. The image trial compared policy variants using the same model, asset and viewport. [Android ink and geometry](../../experiments/wrapper-followup/android/README.md) · [Image control arms](../../experiments/wrapper-followup/image-recheck/results.json)
