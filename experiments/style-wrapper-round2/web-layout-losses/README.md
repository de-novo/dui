# Web layout losses

Research-only follow-up on the three losses measured in [web-layout-controls](../web-layout-controls/README.md). This directory does not modify that experiment, the production renderer, the v1 schema, or the shared live registry. Other meanings stay with their owners.

The live web cell keeps scalar spacing, an axis, and a scroll axis. It drops separate block-start and block-end margins, flex grow / shrink / basis and cross-axis alignment, and the two overflow axes together with the provenance of a shorthand. This variant keeps those declared inputs and lets Chrome collapse, flex, and clip. Used pixels and fixture class names are not written into the candidate.

## Environment

Chrome 151.0.7922.108 on the released research desktop `bx_32uctx97` (default, inbound boat-only). Node v24.22.1. Device scale factor 1, light scheme, reduced motion. Viewports 390×844 and 1440×920. The crop is the top-left 360×300, 108000 pixels. A mismatch is any RGB channel difference above 20. Full-frame comparison uses the screenshot's own width and height (329160 pixels at 390, 1324800 at 1440). The crop is a second comparison.

Resumed once under the shared start lock with `--no-env` and TTL 1800. Capture reused that running desktop and did not resume it again. Stopped at 2026-11-28T19:26:38Z. The baseline was not deleted. Inbound stayed boat-only. No new VM, fork, published port, or secret.

The run39 product-card baseline, cited from [web-layout-controls/evidence/results.json](../web-layout-controls/evidence/results.json), was 0 / 108000 crop at both widths for all five rows. That baseline is the card. This pass does not re-render it.

## Method

Source models are the run39 fixtures. The 390 and 1440 bytes of each row match. `flow-block-390.json` is sha256 `67cd0193ce1480f489f03f58b009acdc128d672e792ff719316f62dd825113ba`. Class tokens stay in `unresolvedStyle` and are counted, then ignored.

Neutral and negative pages are the previous drawer's output, byte for byte, including `flow.inline` and `paint.order`. Addition pages start from that neutral HTML and append declared CSS from the model. A no-op arm (flex or overflow on the block, margins or overflow on the flex row, flex on the scrollports) leaves the previous CSS in place. Plan-only inverses edit the kept plan and do not reread source CSS.

The reference page is the fixture HTML, including its class names. That page is the oracle. The candidate never copies those class names. Reference frames are two navigations of that same HTML, `?frame=a` and `?frame=b`. The predecessor's `repeat` role reloaded the candidate, and its comparator windowed every PNG to 360×300. This pass does neither.

Chrome ran headless on loopback `127.0.0.1` only. Geometry is `getBoundingClientRect` after paint. It is recorded and not fed back into HTML. A clipped child's rectangle still reports the content border box (the green scroll content stays 80×90). Visible ink is the color bounds on the screenshot.

The live registry extract, read and not written, drops the fields this variant keeps:

| cell | kept | dropped |
| --- | --- | --- |
| block | children | blockStart, blockEnd |
| flex | axis, children, spacing | alignItems, basis, grow, shrink |
| scroll | axis, content | overflowX, overflowY |

## Scores

Reference B matches reference A at full frame and crop for every meaning at both widths (0 and 0). Every candidate matches reference B by the same count it matches reference A. Tables below use reference A. `vs neutral` is how far that arm moved from the previous drawer.

`flow.block`, `scroll.axis`, `flow.inline`, and `paint.order` have the same mismatch counts at 390 and at 1440, and for those four the full-frame count equals the crop count. The differing ink sits inside the crop. `layout.axis` does not: the icon is outside the crop.

### flow.block

Previous drawer: children touch. Green `#16745c` is 80×20 at y=20 (1600 pixels). Reference collapse is `max(24px, 16px)`, so the green box is at y=44. That 24px shift is 3200 mismatched pixels (the band the green left and the band it entered).

| arm | vs reference | vs neutral | green y |
| --- | --- | --- | --- |
| neutral | 3200 | | 20 |
| negative, spacing 48 | 3200 | 3200 | 68 |
| margins | 0 | 3200 | 44 |
| flex, no new input | 3200 | 0 | 20 |
| overflow, no new input | 3200 | 0 | 20 |
| combined | 0 | 3200 | 44 |
| inverse, block-end forced to 0, block-start 16 kept | 1280 | 2560 | 36 |

Margins alone, and the combined arm, match the reference. The inverse collapses to 16px and lands between the touching boxes and the reference. Flex and overflow do not move the block.

### layout.axis

The icon is `#921c36`. At 390 the reference icon is 24×24 at (366, 7), 576 pixels, and the crop contains 0 of them (`x` is past 360). The previous drawer shrinks it to 19×24 at (371, 0), 456 pixels, also entirely outside the crop. The crop therefore reads 0 while the whole frame differs by 386. At 1440 the reference icon is 24×24 at x=1416 and the previous drawer is 24×24 at x=466. Both sit outside the crop. The 2629 crop pixels are label ink.

| arm | 390 full | 390 crop | 1440 full | 1440 crop | 390 vs neutral full/crop | 1440 vs neutral full/crop |
| --- | --- | --- | --- | --- | --- | --- |
| neutral | 386 | 0 | 4557 | 2629 | | |
| negative, vertical | 2265 | 1642 | 4557 | 3205 | 2164 / 1642 | 1152 / 576 |
| margins, no new input | 386 | 0 | 4557 | 2629 | 0 / 0 | 0 / 0 |
| flex | 0 | 0 | 0 | 0 | 386 / 0 | 4557 / 2629 |
| overflow, no new input | 386 | 0 | 4557 | 2629 | 0 / 0 | 0 / 0 |
| combined | 0 | 0 | 0 | 0 | 386 / 0 | 4557 / 2629 |
| inverse | 386 | 0 | 3405 | 2629 | 0 / 0 | 1152 / 0 |

Combined and the flex-only arm match at both widths, full and crop. Layout boxes for the combined arm:

- 390: row `align-items: center`. Label 358×38, grow 1, shrink 1, basis 0%. Icon 24×24 at (366, 7), grow 0, shrink 0, basis 24px, `outsideCrop` true.
- 1440: label 1408×19 at y=2.5. Icon 24×24 at (1416, 0), `outsideCrop` true.

The fixture draws those items as `span` elements. The previous drawer, and this candidate, uses `div`. The combined arm still matches by 0 pixels, so that tag substitution does not move pixels on this fixture.

The inverse sets `align-items: flex-start`, every item's shrink to 1, and basis to `auto`, and leaves grow as declared. At 390 the icon still shrinks to 19×24 at x=371, and the arm matches the previous drawer (0 vs neutral). At 1440 the row is wide enough that the icon stays 24×24 and moves to x=1416, which is why the full-frame miss falls from 4557 to 3405 and the crop vs neutral is 0. The crop vs reference stays 2629: the label is top-aligned (y=0, height 19) instead of centered (y=2.5).

### scroll.axis

The first port is the longhand `overflow-x: hidden` (declared text stored on the node). The candidate writes only that longhand. Chrome computes the other axis to `auto`, and the fixture reference computes the same pair. The red content is 160×30; visible ink is 80×30, 2400 pixels.

The second port is the shorthand `overflow: auto`, one declaration for both axes, plus `margin-top: 8px`. The candidate emits `overflow-x: auto; overflow-y: auto`, `data-provenance="shorthand"`, and `data-declared="overflow: auto;"`. The green content's border box stays 80×90. Visible ink on the reference is 80×36 at y=38, 2880 pixels.

| arm | vs reference | vs neutral | green ink |
| --- | --- | --- | --- |
| neutral | 4320 | | 7200 px, 80×90 at y=30, unclipped |
| negative | 6720 | 2400 | 7200 px at y=30; red runs to 160×30 |
| margins, margin-top 8px, overflow unchanged | 4320 | 1280 | 7200 px at y=38, still unclipped |
| flex, no new input | 4320 | 0 | same as neutral |
| overflow, both axes, no margin | 1280 | 4320 | 2880 px, 80×36 at y=30 |
| combined | 0 | 4320 | 2880 px, 80×36 at y=38 |
| inverse, both policies visible, margin kept, provenance kept | 6720 | 3680 | 7200 px at y=38; red runs to 160×30 |

Overflow alone clips and leaves the 8px margin off, so it is closer (1280) and still short of the reference. Margins alone move the port and do not clip it. Combined matches. The inverse keeps the shorthand provenance and the margin, forces both policies to `visible`, and moves away from the reference.

## Regression controls

`flow.inline` and `paint.order` are the previous drawer, unchanged. Both prior zeros were crop-only. This pass scores the whole frame against two independent reference loads.

| meaning | neutral full and crop, vs A and vs B | negative full and crop |
| --- | --- | --- |
| flow.inline | 0 and 0 | 196 and 196 |
| paint.order | 0 and 0 | 440 and 440 |

Same numbers at 390 and 1440. The inline mark is 12×12 at (37, 5), 144 pixels of `#921c36`. The negative removes it (count 0) and the following text slides left. Paint-order boxes are the same in the negative; the 440 pixels are the overlap, green 2000 to 1560 and red 1560 to 2000.

## Regressions

None at either width. The capture check recorded an empty regression list:

- The two reference frames match.
- Both untouched controls stay at 0 on the full frame and the crop, against both references.
- No-op arms match the previous drawer.
- Combined is 0 against the reference, which is below the previous drawer's mismatch at both widths.

## What can map to a native style, and what stays a diagnostic

Measured here: Web can emit the declared CSS and let the engine collapse, flex, and clip. The combined arm is that mapping, and it matches Chrome at both widths on the whole frame and the crop. No native stack was rendered in this pass.

SwiftUI `VStack` and AppKit `NSStackView` take one explicit spacing and do not collapse adjoining margins. The used gap on this fixture is 24px (green at y=44). Writing `max(block-start, block-end)` into that spacing slot would store the used value. The inverse shows the other used gap, 16px (green at y=36), from the same kind of input with one edge zeroed. A single spacing field cannot tell those two declarations apart. Keeping both edges and the block formatting context, and leaving collapse to an engine that implements it, is the web mapping. Folding them for a stack that has only spacing remains a platform diagnostic.

Flex grow, shrink, basis, and `align-items` are a different set of inputs from SwiftUI `layoutPriority` and from UIStackView hugging and compression resistance. On this fixture, shrink 0 and basis 24px keep a 24×24 icon at (366, 7) when the row is 390px wide. Shrink 1 and basis `auto` produce the 19×24 icon at x=371. A priority or a resistance number does not carry that pair, or `align-items: center`.

GPUI / Taffy is the closer flex target: grow, shrink, basis, and alignment are style fields. Its overflow is one `Style.overflow`, and `Display::Block` does not document margin collapse. The flex facts could be passed through. The two overflow axes, the shorthand provenance, and margin collapse would still be a diagnostic against that model.

Compose `Column` / `Row` `weight` is not grow, shrink, and basis. `verticalScroll` is not `overflow-x` plus `overflow-y`. Column spacing is one gap.

Shorthand provenance has no counterpart in those stacks. One source declaration, `overflow: auto`, sets both axes. The longhand port sets only `overflow-x`. The overflow-only arm shows why both pieces are required: clipping both axes without the 8px margin leaves 1280 pixels, and moving the margin without clipping leaves 4320.

Writing mode is absent on these models. Physical `margin-top` is block-start under the initial `horizontal-tb`. A vertical writing mode would still need a platform diagnostic; this variant does not remap physical edges.

## Files

Reader and injection: [variant.mjs](variant.mjs). Checks: [variant.test.mjs](variant.test.mjs). Pages and the registry-drop record: [prepare.mjs](prepare.mjs), [evidence/plans.json](evidence/plans.json), [evidence/expect.json](evidence/expect.json). Capture: [capture.mjs](capture.mjs). Local checks without Chrome: [run.sh](run.sh).

Numbers, color bounds, and layout boxes: [evidence/capture.json](evidence/capture.json). Screenshots were taken on the desktop under `/tmp` and removed at stop. `boat scp` returned 403 `inbound_closed`, and this pass does not open inbound or publish a port, so the PNGs were not copied. The mismatch counts and the `#921c36` / `#16745c` bounds are the retained measurement.
