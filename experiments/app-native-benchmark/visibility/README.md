# Text visibility observer

Standalone regression for the presence-only label check used at Cal.com commit `6e9c499`. That run's `mountedVisibleLabelsInOrder` counted a title when an open shadow tree's `textContent` contained it. At 390×844 both public titles were counted, including a first title with a single visible scanline and a second title below the viewport.

This directory does not change product rendering or other benchmark collectors. It has no package dependencies. Chrome is supplied by `CHROME_PATH` or the usual Linux binary paths.

## Metric

`observer.mjs` keeps DOM existence, hit testing, and readability separate. Raw rectangles, fractions, clip chains, and hit points stay on the result.

| Fact | Meaning |
|---|---|
| DOM existence | A text node in the mounted shadow tree or the native control contains the string. |
| Hit-test candidate | The previous positive result. Geometry clears the 1px and half-area gates, and no `elementsFromPoint` sample is covered. A miss, a `pointer-events: none` cover, an inert cover, and a shadow retarget all look clear here. This field is not readability. |
| Readable target | True only as a geometric and supported-stack candidate. False when an opaque unhittable cover or a normal hit occluder is confirmed. Null when the paint stack is unsupported, including an empty hit stack, a replaced element, a painting pseudo, nested stacking, or unproven cross-shadow order. A screenshot is the independent primary proof. |
| Scrolled visibility | The whole text range sits in a scroll container's overflow, outside the current scrollport. |

`presenceOnly` repeats the old shadow `textContent` check. A row is a presence false positive when that check is true and `readableTarget` is false. `hitTestFalseClear` is the hole in the previous positive: `hitTestCandidate` is true and `readableTarget` is not.

On the original synthetic card the title lives in an open shadow under an inert host. `elementsFromPoint` returns `#stage`, which contains the title, so the old positive calls the title readable even when a later shadow sibling paints over it. The same miss happens for an opaque `pointer-events: none` cover and a sibling inert cover. A fully transparent cover is recorded and is not paint. An empty hit stack on a geometrically visible target withholds readability instead of clearing it. Chrome's root-element fallback, html or body alone, is that same empty stack. The 1px clip stays a geometry negative. Multiline text is sampled per line box, so a cover on the second line does not clear the first line's points and does not get missed by a single union box.

Opacity 0, `visibility: hidden`, and `display: none` still suppress readability. Non-axis-aligned transforms are recorded and both `hitTestCandidate` and `readableTarget` are null. A visible `img`, `canvas`, `svg`, `video`, `iframe`, `object`, or `embed` stays unsupported even when its CSS background is transparent, so a `pointer-events: none` image cannot clear the text. `compareDocumentPosition` across shadow trees is disconnected and may include an implementation-specific order bit; that bit is not paint order. Host order is used only when both hosts share a tree and neither has a z-index or another stacking context. Nested stacking contexts and painting `::before` / `::after` pseudos also withhold `readableTarget`. Background images, shadows, filters, masks, partial opacity, and any other unresolved stack do the same. `readableTarget: true` is a geometric and supported-stack candidate, not visual readability. A screenshot remains the independent primary proof.

## Run

```sh
node experiments/app-native-benchmark/visibility/run.mjs \
  --out experiments/app-native-benchmark/visibility/results/linux-chrome.json
```

The runner opens the synthetic card and native control in Chrome at 1440×920 and 390×844 with `deviceScaleFactor` 1 and mobile emulation off. Cases: fully visible, fully clipped, 1px visible, occluded, scrolled, rotated clip, axis-aligned scale, opaque `pointer-events: none` cover, sibling inert cover, transparent cover, shadow-internal cover, empty hit stack, multiline, a second-line cover, opaque replaced elements (`img`, `canvas`, `svg`), proven and unproven cross-shadow order, a nested stacking context, and a painting pseudo-element. The command exits non-zero when an expectation fails. Output is public measurement JSON only.

To measure an existing page without changing it, inject `observer.mjs` and call `duiVisibility.observeVisibility` on the same document. Do not write the result back into the page and do not treat that call as a parity capture. Read `readableTarget` and `readability`. Use `hitTestCandidate` only to show what the old hit test would have cleared. `null` means the helper does not know; it is neither readable nor a confirmed cover.
