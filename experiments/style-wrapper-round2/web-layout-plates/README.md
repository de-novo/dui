# Web layout plates

Labeled frames for the five web layout rows. The ordinary v1 table is left as it is. Where that draw drops declared margins, flex grow / shrink / basis / alignment, or the two overflow axes, the mismatch is recorded as a loss. The 16-meaning inventory is not edited.

Chrome 151.0.7922.108 on the private desktop `bx_32uctx97` (default, inbound boat-only). Node v24.22.1. Device scale factor 1, light scheme, reduced motion. Viewports 390×844 and 1440×920. The fixed crop is the top-left 360×300, 108000 pixels. A mismatch is any RGB channel difference above 20. Full-frame comparison uses the screenshot's own size: 329160 pixels at 390, 1324800 at 1440.

One resume, `--no-env`, TTL 1800, inside the 10 minutes after the 2026-11-28T19:26:38Z stop. No new VM, fork, named snapshot, published port, secret, or inbound change. The capture listened on `127.0.0.1` only. Scratch was removed, then the VM stopped at 2026-11-28T19:42:06Z. The stop was not forced. Snapshot status was completed. Inbound stayed boat-only.

## Frozen inputs

On the Linux capture host, run `node experiments/style-wrapper-round2/web-layout-plates/capture.mjs` from the checkout with Chrome and Node installed. It checks the recorded model and HTML hashes before painting and writes a fresh comparison under `out/`. Select another output directory with `DUI_CAPTURE_OUT`.

The pages are the recorded [web-layout-losses](../web-layout-losses/evidence/pages) HTML. The models are the run39 fixtures. Both were hashed before Chrome started. `flow-block-390.json` is sha256 `67cd0193ce1480f489f03f58b009acdc128d672e792ff719316f62dd825113ba`, and the 1440 file is the same bytes. All 10 model files and all 30 pages matched [frozen-input.json](frozen-input.json). That file's sha256 is `6e3b3b46c78d0158000da1116355368a9b869974961a72d379fafb11095cef0d`. The kept-field reader matched the recorded plan.

## What the table keeps

The live registry has 16 meanings. This run reads that list and does not write it. The optional fields below are not members of those meanings. `registry.extract` drops them today:

| cell | table fields | dropped on extract |
| --- | --- | --- |
| flow.block | children, spacing | blockStart, blockEnd |
| layout.axis | axis, children, spacing | alignItems, basis, grow, shrink |
| scroll.axis | axis, offset, content | overflowX, overflowY |

The other thirteen meanings are flow.inline, layout.grid, layout.overlay, text.run, image.fit, control.edit, control.action, list.items, navigation.destination, style.winner, style.default, length.resolve, and paint.order. None of those ids gained a field here.

The v1 table draw is the neutral page: `drawFacts` with only the table fields. The extended candidate is the combined arm, which appends the dropped declarations and lets Chrome collapse, flex, and clip. Reference A and reference B are two loads of the fixture HTML. Repeat is a second load of the neutral page. Combined-repeat is a second load of the extended page. Negative, inverse, and the single-field arms are the recorded supplementary pages.

## Scores

Reference B matches reference A at full frame and crop for every meaning (0 and 0). Every repeat matches its own page (0 and 0). `flow.inline` and `paint.order` stay at 0 on the full frame and the crop, against both references. The regression list is empty.

The unextended table loses pixels on the three rows whose declarations the registry drops:

| meaning | 390 full | 390 crop | 1440 full | 1440 crop | extended vs Chrome, both widths |
| --- | ---: | ---: | ---: | ---: | ---: |
| flow.block | 3200 / 329160 | 3200 / 108000 | 3200 / 1324800 | 3200 / 108000 | 0 |
| layout.axis | 386 / 329160 | 0 / 108000 | 4557 / 1324800 | 2629 / 108000 | 0 |
| scroll.axis | 4320 / 329160 | 4320 / 108000 | 4320 / 1324800 | 4320 / 108000 | 0 |

The 390 flex crop is 0 because the icon is outside it. The full frame still differs by 386, and that entire difference sits in x=330..389.

### layout.axis at 390, x=366

`#921c36` on the Chrome frame is 24×24 at (366, 7), 576 pixels. The fixed crop contains 0 of them. The v1 table draws 19×24 at (371, 0), 456 pixels, also 0 inside the crop. The window x=330, y=0, 60×48 contains both icons and all 386 mismatched pixels. The extended candidate matches Chrome in that window (0 / 2880) and on the full frame. [High-contrast crop](evidence/plates/plate-layout.axis-390-x366.png). The black line is x=360.

## Source provenance

Provenance is the model location of the declaration. `data-provenance` and `data-declared` on the candidate are annotations written by the drawer. They are not this record.

| declaration | where |
| --- | --- |
| `margin-bottom: 24px` | src/flow-block.css:1:6, block-end of Block@0.0 |
| `margin-top: 16px` | src/flow-block.css:2:6, block-start of Block@0.1 |
| `align-items: center` | src/layout-axis.css:1:44 |
| label `flex-grow: 1`, `flex-shrink: 1`, `flex-basis: 0%` | src/layout-axis.css:2 |
| icon `flex-grow: 0`, `flex-shrink: 0`, `flex-basis: 24px` | src/layout-axis.css:3 |
| `overflow-x: hidden` | src/scroll-axis.css:1:37, longhand, horizontal |
| `overflow: auto` | src/scroll-axis.css:3:37, shorthand, both axes |
| `margin-top: 8px` | src/scroll-axis.css:3:53, on the shorthand port |

`flow.inline` and `paint.order` have no dropped margin, flex, or two-axis declaration on these models.

## Invalid controls

- The 360×300 crop starts at x=0. On layout.axis at 390 its 0 mismatch does not see the icon at x=366.
- Flex or overflow on the block, margins or overflow on the flex row, and flex on the scrollports add none of the dropped fields. Each of those arms matched the v1 table (0 vs neutral) at both widths. That match does not show the dropped fields are unused.
- DOM `data-provenance`, `data-declared`, and `data-arm` are not source locations.
- Class tokens stay in `unresolvedStyle`. They are counted and ignored.

`flow.inline` and `paint.order` held at 0. Their negatives still move pixels: 196 and 440, full frame and crop, both widths. Those two are the regression controls.

## Copy

PNG and JSON only, tar sha256 `2d3119c1c6f6812ac13c63e6e551db0a2a574c5b9eec0147de8d45cb1963b336`, 402094 bytes. Twenty chunks of 20480 bytes, the last one 12974. `boat push` and `scp` returned inbound closed. Chunks came back with `boat exec` and `base64 -w0`. A truncated JSON body was not decoded. Every chunk hash matched before append, the tar hash matched, and all 186 extracted files matched. 183 PNG, 3 JSON. Per-frame sha256 and length: [evidence/results.json](evidence/results.json) `files`.

Plates, painted on the VM from the full-frame bitmaps:

- [flow.block 390](evidence/plates/plate-flow-block-390.png) · [1440](evidence/plates/plate-flow-block-1440.png)
- [flow.inline 390](evidence/plates/plate-flow-inline-390.png) · [1440](evidence/plates/plate-flow-inline-1440.png)
- [layout.axis 390](evidence/plates/plate-layout-axis-390.png) · [1440](evidence/plates/plate-layout-axis-1440.png) · [x=366](evidence/plates/plate-layout.axis-390-x366.png)
- [scroll.axis 390](evidence/plates/plate-scroll-axis-390.png) · [1440](evidence/plates/plate-scroll-axis-1440.png)
- [paint.order 390](evidence/plates/plate-paint-order-390.png) · [1440](evidence/plates/plate-paint-order-1440.png)

Columns are Chrome, the v1 table, the extended candidate (or the table repeat on the two controls), and the v1-vs-Chrome diff. Red is a channel delta above 20. Blue is a delta from 1 through 20.

Raw frames are `evidence/raw/<file>-<width>-<role>.png` plus the 360×300 `*-crop.png`. Roles are reference-a, reference-b, neutral, repeat, negative, and on the three loss rows also margins, flex, overflow, combined, inverse, and combined-repeat.

Numbers: [evidence/summary.json](evidence/summary.json). Geometry and per-frame metrics: [evidence/observations.json](evidence/observations.json). Transfer check: [transfer.json](transfer.json).
