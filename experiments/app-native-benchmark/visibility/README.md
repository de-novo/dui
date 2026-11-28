# Text visibility observer

Standalone regression for the presence-only label check used at Cal.com commit `6e9c499`. That run's `mountedVisibleLabelsInOrder` counted a title when an open shadow tree's `textContent` contained it. At 390×844 both public titles were counted, including a first title with a single visible scanline and a second title below the viewport.

This directory does not change product rendering or other benchmark collectors. It has no package dependencies. Chrome is supplied by `CHROME_PATH` or the usual Linux binary paths.

## Metric

`observer.mjs` separates three facts and keeps the raw rectangles, fractions, clip chain, and hit points:

| Fact | Meaning |
|---|---|
| DOM existence | A text node in the mounted shadow tree or the native control contains the string. |
| Readable target | More than half of the text-range area is inside the viewport and every ancestor clip, the visible band is taller than 1 CSS pixel, and interior hit points are not covered. |
| Scrolled visibility | The whole text range sits in a scroll container's overflow, outside the current scrollport. |

`presenceOnly` repeats the old shadow `textContent` check. A row is a false positive when that check is true and the readable target is false.

Hit testing walks `elementsFromPoint`. An inert element that does not contain the text is not an occluder, so an inert preview shell does not hide its own text. Opacity 0 and `visibility: hidden` suppress readability. Non-axis-aligned transforms are recorded and `readableTarget` is null, because clip intersection uses axis-aligned boxes.

## Run

```sh
node experiments/app-native-benchmark/visibility/run.mjs \
  --out experiments/app-native-benchmark/visibility/results/linux-chrome.json
```

The runner opens the synthetic card and native control in Chrome at 1440×920 and 390×844. Cases: fully visible, fully clipped, 1px visible, occluded, scrolled, plus a rotated clip (unsupported transform) and an axis-aligned scale. The command exits non-zero when an expectation fails. Output is public measurement JSON only.
