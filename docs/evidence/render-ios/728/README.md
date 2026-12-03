# iOS select and corner-radius evidence for PR 728

Issues: #715 and #721. Renderer: SwiftUI hosting a UIKit exact-position canvas. Expanded models came from the coordinator-owned real-screen harness outputs and were laid out with `dui layout-boxes --measurer adapters/render-macos/.build/debug/dui-coretext-measurer`. Captures are iPhone 14 Simulator screenshots at 390×844 logical points (1170×2532 pixels at scale 3), downscaled to CSS points for comparison here.

## Obora login gate

| viewport | compared | x within 2px | y within 2px | width within 2px | height within 2px | all axes within 2px |
|---|---:|---:|---:|---:|---:|---:|
| 390×844 | 25/25 | 100.0% | 100.0% | 100.0% | 100.0% | 100.0% |

Report: [390 geometry](obora-login-390-geometry.json). The exported [iOS frame file](obora-login-390.frames.json) has the same 29 rows and coordinates as the shared layout output.

[Chrome / iOS side-by-side](obora-login-390-side-by-side.png)

The shared capture paints the expanded model's input value (`mock email`); the static Chrome oracle's controlled input is empty. That runtime-state difference is visible in the image and is not a geometry mismatch.

## dui site index evidence (not a geometry gate)

[Chrome / iOS side-by-side](site-index-390-side-by-side.png)

At 390×844 the header language picker is one closed `EN` control rather than stacked option boxes. Buttons are painted with rounded corners from their per-corner radius longhands. The static-site capture remains evidence only; complete static-site inline formatting is still a documented open gap. The exported [site frame file](site-index-390.frames.json) records the painted shared-layout rows.

## Synthetic fixture

Fixture: [select-radii-model.json](synthetic/select-radii-model.json). Comparison: [comparison.json](synthetic/comparison.json). Render-web reference image: [render-web.png](synthetic/render-web.png).

| fixture node | render-web size | dui-layout size | result |
|---|---:|---:|---|
| four different corner radii | 122×72 | 122×72 | pass |
| closed native select | 200×19 | 199.852×19 | pass, 0.148px width delta |
| author-styled select | 170×36 | 170×36 | pass |

All three rows are within the required 2px threshold. The dui-layout output contains no `option` boxes.

## Checks

- `python3 adapters/render-ios/tools/prove.py`: 3 passed, 0 failed.
- `python3 adapters/render-ios/tools/test_round1.py`: pass.
- `python3 adapters/render-ios/tools/test_color_scheme.py`: pass.
- iOS glyph coverage probe: pass.
- `cd adapters/render-macos && swift test`: 42 tests, 0 failures (shared Apple painter source).
- `npm run lint`: pass.
- `npm run format:check`: pass.
