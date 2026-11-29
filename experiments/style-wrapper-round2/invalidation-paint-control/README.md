# Paint versus hit-test on the warm style cohort

The 18 heading-color rows in the [warm dui-site style run](../invalidation-paired/evidence/style-cohort-warm/NOTE.md) changed the computed color and still recorded no clock. The mounted heading is painted. The old clock missed it because hit testing never lands on the heading.

Measured on the same host, Boat `bx_8n7e9nby` (`dui-render-web`), inbound boat-only, `--no-env`, TTL 1800. Resume logged `2026-11-29T21:05:44Z`. Guest hostname `box-node-dc32ac1c9164536c`. Chrome `151.0.7922.108`. Node `v24.22.1`. Release binary SHA-256 `4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c`. The visibility observer is the file from `44e69f0067a142d111af61d7faa27ac08814e7cb`, SHA-256 `64a0063a4703967c44fbca8e09428348c007d87219aee9ef5d36c237fa8b2b8e`. Probe table SHA-256 `55d88bb43416fd66946f59a70e5bfeb346a54ad2b8abed53af541c4f1328ec71`. Viewport is 1440×920 and 390×844, device scale 1, reduced motion. Scratch was `/home/user/h3-paint-control`. The site files were restored to their pre-run bytes. No other checkout was written.

## What the mounted card does

One selected home card at each width, overview, screen `route:/`, full lane. The heading text is `Make the code the single source of truth for development and UI.`

| | 1440 | 390 |
|---|---|---|
| Card | `screen-card selected screen-card-large`, id `/` | `mobile-deck-card selected`, id `route:/` |
| Ink | two line boxes, about 141×7 and 67×7 CSS px, at (783, 83) | four line boxes, about 31 px tall, union clip (33, 458, 309×122) |
| Heading `pointer-events` | `none` | `none` |
| `-webkit-text-fill-color` before the edit | `rgb(244, 244, 246)` | `rgb(244, 244, 246)` |
| Scroll | not scrolled out, geometric fraction 1 | not scrolled out, geometric fraction 1 |

`pointer-events: none` is inherited. From the `h1` through `div.dui-document-body` every ancestor is `none`. The open-shadow host `div.approximate-model-content` is also `pointer-events: none`, `overflow: hidden`, `inert`, and `aria-hidden="true"`. Its computed background is `rgb(11, 11, 14)`. The next ancestor, `div.approximate-model-frame`, is the first box with `pointer-events: all` at 1440 and `auto` at 390. That frame is `overflow: hidden` and its computed background is white.

Hit testing therefore skips the heading and the rest of the shadow tree. `document.elementFromPoint` and `shadowRoot.elementFromPoint` both return the frame. `Node.contains` does not cross the shadow boundary, so the frame is neither the heading nor a child of it. The old `paintedNode` test requires the shadow hit to be the heading or inside it, so it stays false after the computed color has already changed. That is the whole miss.

The frame is not an opaque sheet over the glyphs. The shadow host paints the dark page, and the heading paints above that. The white frame background is the box that receives the pointer because everything above it opted out of hit testing. The validated observer walks the flat tree, so the frame counts as an ancestor of the text. It records `documentRetarget: true` and still reports `readableTarget: true` and `hitTestCandidate: true`. `readableTarget` is the paint-stack result. `hitTestCandidate` is the older positive and is not the clock.

Accessibility follows the host, not the pixels. The heading has no explicit role. The host is inert and `aria-hidden="true"`, so the painted heading is not an accessibility target. There is no `::before` or `::after` content on the heading.

## Pixel evidence

Crops use the before-edit ink union and the same rectangle after the local `#b42318` edit. Sentinel is `rgb(180, 35, 24)`. Near means every channel is within 48 of that color and red exceeds both other channels by more than 30. The negative crop is the 28×28 rectangle at (8, 8), which does not intersect the heading. The occluded crop is that same heading rectangle after a fixed `rgb(0, 128, 0)` cover. A separate 48×24 swatch is the method control: solid sentinel, then the same rectangle covered in the same green.

| Crop | 1440 | 390 |
|---|---|---|
| Heading changed by more than 8 | 599 / 2556 | 9406 / 37698 |
| Exact sentinel after | 4 | 5841 |
| Near sentinel after | 197 | 7133 |
| Negative changed by more than 8 | 0 / 784 | 0 / 784 |
| Occluded cover mean | `0, 128, 0` | `0, 128, 0` |
| Occluded near sentinel | 0 | 0 |

At 390 the type is large enough that 5841 pixels are the exact sentinel. At 1440 the card is scaled, so the ink is about 7 CSS pixels tall and only 4 pixels land on the exact color; 197 are near it, and the context crop shows the same red type. The negative rectangle does not move. The green cover removes every sentinel pixel, which is the same test the swatch passes: its before mean is exactly `180, 35, 24` and its covered mean is exactly `0, 128, 0`.

390 before and after, then the occluded control:

![390 heading before the color edit](evidence/390/heading-before.png)

![390 heading after the sentinel color](evidence/390/heading-after.png)

![390 heading crop covered in green](evidence/390/heading-occluded.png)

1440 context, same card, before and after:

![1440 heading context before](evidence/1440/context-before.png)

![1440 heading context after](evidence/1440/context-after.png)

The heading is renderable at the mounted state on both widths. The run continued to the three lanes.

## Clock

The clock starts when `writeFileSync` returns, using Node `performance.timeOrigin + performance.now()`. It stops at the second animation-frame callback after both of these are true: the edit condition holds, and `duiVisibility.observeVisibility` reports `readableTarget === true` for that text. For a color probe the condition is the selected in-view home heading's computed color equaling the browser-normalized sentinel. For the unrelated probe it is the examples sentinel text being readable while the home heading's text and color stay unchanged.

`readableTarget` null or false, including offscreen geometry and a withheld paint stack, leaves `totalMs` null. Those rows are unresolved. They are not misses and they are not filled from the earlier warm run. The arm round-trip, the watcher, and the two frames are inside the interval. It is an upper bound, not a hardware presentation time. Node and Chrome each supply their own `timeOrigin`; both are on this machine.

Screenshot time is not in `totalMs`. After each width finished, one heading-box screenshot was timed on its own. Those durations are `pixelAcquisitionMs` below.

## Three lanes

Same four probes, lanes `full`, `route`, and `neutral`. Deadline 7000 ms. The first probe in each width is local color and is kept out of the warm median and nearest-rank p95. Unresolved rows stay out of both. No sample is at or below 66 ms. This table is not a speed claim, and it does not re-check fresh model hashes. The earlier warm run already recorded `modelAgrees` on all 24 samples; those hashes were not rewritten and were not measured again here.

| Lane | Width | First ms | Warm n | Warm median | Warm p95 | Measured | Unresolved | Pixel acquisition ms |
|---|---:|---:|---:|---:|---:|---:|---|---:|
| full | 1440 | 1105.836 | 3 | 173.263 | 224.098 | 4 | | 49.892 |
| full | 390 | 148.609 | 2 | 157.505 | 158.648 | 3 | unrelated, geometry, scrolled out | 35.392 |
| route | 1440 | 990.032 | 3 | 210.221 | 281.528 | 4 | | 149.962 |
| route | 390 | 166.505 | 2 | 180.241 | 190.726 | 3 | unrelated, geometry, scrolled out | 48.223 |
| neutral | 1440 | 1171.282 | 3 | 213.656 | 235.453 | 4 | | 135.356 |
| neutral | 390 | 164.519 | 2 | 175.553 | 179.427 | 3 | unrelated, geometry, scrolled out | 36.638 |

Every measured sample has `readableTarget: true`, `hitTestCandidate: true`, and `legacyPasses: false`. The old heading hit test would still have produced a null clock. The three nulls are the examples heading at 390: the sentinel text is in the mounted shadow tree, `geometricFraction` is 0, and `scrolledVisibility` is true. The home heading stayed `rgb(244, 244, 246)`. Those three rows stay unresolved.

Per-sample milliseconds, with the legacy hit test still false:

| Lane | Width | Probe | Clock | Color or reason |
|---|---:|---|---:|---|
| full | 1440 | local-style | 1105.836 | `rgb(180, 35, 24)` |
| full | 1440 | inherited-style | 167.916 | `rgb(29, 78, 216)` |
| full | 1440 | shared-file | 224.098 | `rgb(180, 35, 24)` |
| full | 1440 | unrelated | 173.263 | home unchanged, examples text readable |
| full | 390 | local-style | 148.609 | `rgb(180, 35, 24)` |
| full | 390 | inherited-style | 156.362 | `rgb(29, 78, 216)` |
| full | 390 | shared-file | 158.648 | `rgb(180, 35, 24)` |
| full | 390 | unrelated | unresolved | geometry, scrolled out |
| route | 1440 | local-style | 990.032 | `rgb(180, 35, 24)` |
| route | 1440 | inherited-style | 281.528 | `rgb(29, 78, 216)` |
| route | 1440 | shared-file | 210.221 | `rgb(180, 35, 24)` |
| route | 1440 | unrelated | 192.271 | home unchanged, examples text readable |
| route | 390 | local-style | 166.505 | `rgb(180, 35, 24)` |
| route | 390 | inherited-style | 169.756 | `rgb(29, 78, 216)` |
| route | 390 | shared-file | 190.726 | `rgb(180, 35, 24)` |
| route | 390 | unrelated | unresolved | geometry, scrolled out |
| neutral | 1440 | local-style | 1171.282 | `rgb(180, 35, 24)` |
| neutral | 1440 | inherited-style | 235.453 | `rgb(29, 78, 216)` |
| neutral | 1440 | shared-file | 213.656 | `rgb(180, 35, 24)` |
| neutral | 1440 | unrelated | 196.817 | home unchanged, examples text readable |
| neutral | 390 | local-style | 164.519 | `rgb(180, 35, 24)` |
| neutral | 390 | inherited-style | 171.678 | `rgb(29, 78, 216)` |
| neutral | 390 | shared-file | 179.427 | `rgb(180, 35, 24)` |
| neutral | 390 | unrelated | unresolved | geometry, scrolled out |

With two or three warm samples, nearest-rank p95 is the largest of them. Server `extractionMs` on these edits is about 21–25 ms and is the process timer from the hot-edit log, not this clock. Raw rows are in [cohort/cohort.json](cohort/cohort.json). The mounted-card dump is in [evidence/inspection.json](evidence/inspection.json).

Unforced stop `stop_d1901999f45f2b11` completed `2026-11-29T21:14:05.805Z`. `state=stopped`. `lastSnapshotStatus=completed`, verified `2026-11-29T21:14:05.710Z`. `url` is null. Inbound stayed boat-only. No other sandbox was stopped.
