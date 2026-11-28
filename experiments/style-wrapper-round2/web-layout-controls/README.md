# Web layout controls

The five rows below matched Chrome in the earlier wrapper study because they stayed on the unmodified product card. This pass reads each one from the source model, lowers it through the web table, and draws only that operation. The candidate is not the card. A second draw changes one plan field. Pixel direction is judged on that pair.

Chrome 151.0.7922.108 on Boat `bx_32uctx97`, Node 24.22.1, DPR 1, light scheme, reduced motion. Viewports are 390×844 and 1440×920. The crop is the top-left 360×300, 108000 pixels. A mismatch is any channel difference above 20. Every repeat matched its candidate with 0 mismatches. The 390 and 1440 source models for each row are the same bytes, so the fact does not depend on the viewport.

The run39 card baseline, on this same crop and threshold, was 0 / 108000 at both widths for all five rows. That baseline is the card. It is not evidence that a wrapper consumed the fact.

| Meaning | Draw | Candidate vs reference, 390 and 1440 | Field change | Consumes the field |
|---|---|---:|---|---|
| flow.block | block-format | 3200 / 108000, 3200 / 108000 | declared spacing 48 | spacing yes; authored margins no |
| flow.inline | inline-layout | 0 / 108000, 0 / 108000 | mark run removed | yes |
| layout.axis | flex-layout | 0 / 108000, 2629 / 108000 | axis set to vertical | yes; basis and alignment no |
| scroll.axis | scrollport | 4320 / 108000, 4320 / 108000 | horizontal axis removed | horizontal yes; shorthand port no |
| paint.order | paint-stacking-context | 0 / 108000, 0 / 108000 | depth removed | yes |

## flow.block

`src/flow-block.css` declares `margin-bottom: 24px` on the first child and `margin-top: 16px` on the second. The model stores those lengths. It does not declare `display:block` or a single gap. The reader still selects `display:block` because both elements are `div`s, and it records that inference. It does not fold the two margins into `spacing`. That is the table loss `margin-collapse`.

The reference gap is 24px: the green box starts at y=44 under a 20px red box. The candidate has no spacing, so the green box starts at y=20 and the boxes touch. Removing the margin declarations leaves the same neutral fact, which is why a margin deletion cannot show consumption. The drawn alternate sets only `spacing` to 48. The green box then starts at y=68, a 48px gap. The drawer consumes `spacing`. The authored fixture still does not supply it, so the reference match stays unresolved.

## flow.inline

`src/flow-inline.css:2` is `display: inline-block` on a 12×12 `#921c36` box between the runs `가 A ` and ` z`. The reader emits `inline-formatting-context` with those three runs. Direction is absent. The wrapper elements around the text are recorded as `anonymous-boxes` and flattened.

The candidate matches the reference exactly at both widths. The mark is a 12×12 block at x=37, 144 pixels. Removing that inline-block element from the model, then reading again, drops the mark. The negative crop has 0 pixels of `#921c36`, and the following text slides left to x=37. The candidate consumes the mark run. The missing direction and the flattened wrappers do not move pixels on this fixture.

## layout.axis

`src/layout-axis.css:1` is `display: flex`, `flex-direction: row`, and `gap: 8px`. The fact is `axis: horizontal`, `spacing: 8`, and the two children. `flex-grow`, `flex-shrink`, `flex-basis`, and `align-items` are recorded as `flex-basis-and-shrink` and are not drawn.

Deleting `flex-direction` leaves the axis unset. The draw then omits `flex-direction`, and the flex initial value is row, so that deletion would not move pixels. The alternate sets only `axis` to `vertical`.

At 390 the candidate icon is on the row at x=371, squeezed to 19px wide because shrink was not kept. It sits outside the 360px crop, and the crop matches the reference. At 1440 the candidate icon is 24×24 at x=466, still outside the crop, while the label ink inside the crop differs by 2629 pixels. That miss is the lost alignment and basis, not the axis. In both viewports the vertical alternate places the 24×24 icon at x=0 below the label (y=46 at 390, y=27 at 1440). The axis field moves the icon from the row onto the next line.

## scroll.axis

Two ports are read as `overflow:auto`.

The first declaration is `overflow-x: hidden` at `src/scroll-axis.css:1`. The longhand names a horizontal axis. The keyword `hidden` is not a neutral field (`overflow-policy`). There is no scroll offset. The candidate clips the 160×30 red content to the 80×30 port. Removing only `axis` lets the red ink run to 160px wide. That is the field being consumed. The same pair is identical at 1440.

The second declaration is the shorthand `overflow: auto` at `src/scroll-axis.css:3`. The model kept only `overflowX`. One `axis` field cannot say both axes, so the axis is unresolved and the port is not clipped. The 8px `margin-top` is also outside `axis`, `offset`, and `content`, so the green box starts at y=30 instead of y=38 and is 90px tall. The reference green is clipped to 36px at y=38. Deleting the missing axis does not change the green. Source removal drops both scroll facts entirely; the drawn negative keeps the boxes and deletes only the axis, so the boxes themselves are not the thing that disappears.

## paint.order

`z-index` values 2, 1, and 1 are the `depth` field, from `src/paint-order.css`. The draw is `paint-stacking-context`: position and size come from the model, and `z-index` is emitted only from `depth`. The element tree is kept, so the parent depth can isolate its child. The table still lists `context-isolation` because depth has no separate context flag.

The overlap center is (47, 38). Reference and candidate are both `#16745c` there, and the crops match exactly. The green box contributes 2000 pixels and the red box 1560, which is the 440px overlap covered by green. Removing `depth` leaves tree order. The same pixel becomes `#921c36`, the red count rises to 2000, and the green count falls to 1560. Those 440 pixels are the whole negative mismatch. Source removal would have dropped the fact and the boxes with it; the drawn negative keeps the boxes and deletes only depth.

## Files

Reader and draw: [read.mjs](read.mjs), [draw.mjs](draw.mjs). Plans and pages: [prepare.mjs](prepare.mjs). Chrome capture, loopback only: [capture.mjs](capture.mjs). Numbers: [evidence/results.json](evidence/results.json). Crops are `evidence/raw/*-crop.png`.
