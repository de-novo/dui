# Android shared-layout evidence

Explicit emulator verification for issue #722. Captures are 390x844 logical px on the existing `dui-compose-api37` AVD with `wm density 160` (dp == px), font scale 1.0. The before image is the legacy Compose native-layout path; the after image paints the shared `dui-layout` boxes and `textLines` fragments.

## Geometry

| screen | compared | within 2px | within 4px | root causes | max abs delta px |
|---|---:|---:|---:|---:|---:|
| Obora login (gate) | 25/25 | 100.0% | 100.0% | 0 | 1.3125 |
| dui site index (evidence) | 187/187 | 10.2% | 13.4% | 23 | 222.5957 |

Obora is the gate: all 25 visible elements are within 2px of Chrome on x, y, width and height. The Korean labels are visible, on one line and centered in `obora-after.png`; compare `obora-chrome.png`. The static-site comparison remains evidence for known cascade/inline-layout gaps, not a pass gate.

## Glyph coverage

| probe | measured width | height | ascent | measured missing | painted missing |
|---|---:|---:|---:|---:|---:|
| `한국어 中文 😀` with missing first family | 155.859375 | 28 | 22 | 0 | 0 |

`tools/test_glyph_coverage.py` also requires non-background glyph pixels in the emulator capture.

## Images

| reference | Android before | Android after |
|---|---|---|
| ![Chrome Obora](obora-chrome.png) | ![Android before](obora-before.png) | ![Android after](obora-after.png) |
| ![Chrome site](site-chrome.png) | — | ![Android site after](site-after.png) |
