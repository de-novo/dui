# macOS select and corner-radius evidence for PR 728

Issues: #715 and #721. Renderer: SwiftUI hosting the shared exact-position AppKit canvas. Expanded models came from the coordinator-owned real-screen harness outputs and were laid out with `dui layout-boxes --measurer adapters/render-macos/.build/debug/dui-coretext-measurer`.

## Obora login gate

| viewport | compared | x within 2px | y within 2px | width within 2px | height within 2px | all axes within 2px |
|---|---:|---:|---:|---:|---:|---:|
| 390×844 | 25/25 | 100.0% | 100.0% | 100.0% | 100.0% | 100.0% |
| 1440×920 | 25/25 | 100.0% | 100.0% | 100.0% | 100.0% | 100.0% |

Reports: [390 geometry](obora-login-390-geometry.json), [1440 geometry](obora-login-1440-geometry.json).

### 390×844

[Chrome / macOS side-by-side](obora-login-390-side-by-side.png)

### 1440×920

[Chrome / macOS side-by-side](obora-login-1440-side-by-side.png)

The shared capture paints the expanded model's input value (`mock email`); the static Chrome oracle's controlled input is empty. That runtime-state difference is visible in the image and is not a geometry mismatch.

## dui site index evidence (not a geometry gate)

[Chrome / macOS side-by-side](site-index-1440-side-by-side.png)

At 1440×920 the header language picker is one closed `EN` control rather than stacked option boxes. The header and hero buttons are painted with rounded corners from their per-corner radius longhands. The static-site capture remains evidence only; complete static-site inline formatting is still a documented open gap.

## Synthetic fixture

Fixture: [select-radii-model.json](synthetic/select-radii-model.json). Comparison: [comparison.json](synthetic/comparison.json). Render-web reference image: [render-web.png](synthetic/render-web.png).

| fixture node | render-web size | dui-layout size | result |
|---|---:|---:|---|
| four different corner radii | 122×72 | 122×72 | pass |
| closed native select | 200×19 | 199.852×19 | pass, 0.148px width delta |
| author-styled select | 170×36 | 170×36 | pass |

All three rows are within the required 2px threshold. The dui-layout output contains no `option` boxes.

## Checks

- `cd adapters/render-macos && swift test`: 42 tests, 0 failures.
- `python3 adapters/render-ios/tools/prove.py`: 3 passed, 0 failed (shared Apple source compile coverage).
- `python3 adapters/render-ios/tools/test_round1.py`: pass.
- `python3 adapters/render-ios/tools/test_color_scheme.py`: pass.
- iOS glyph coverage probe: pass.
- `cargo test --workspace --locked` on Boat VM `bx_787er72e`: pass, exit 0.
- `npm run lint`: pass.
- `npm run format:check`: pass.
