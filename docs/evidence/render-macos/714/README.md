# macOS shared-layout evidence for PR 714

Issue: #713. Renderer: SwiftUI hosting the shared exact-position AppKit canvas. Expanded models were produced with the real-screen harness on 2026-12-04 and laid out with `dui layout-boxes --measurer adapters/render-macos/.build/debug/dui-coretext-measurer`.

## Obora login gate

| viewport | compared | x within 2px | y within 2px | width within 2px | height within 2px | all axes within 2px |
|---|---:|---:|---:|---:|---:|---:|
| 390×844 | 25/25 | 100.0% | 100.0% | 100.0% | 100.0% | 100.0% |
| 1440×920 | 25/25 | 100.0% | 100.0% | 100.0% | 100.0% | 100.0% |

Reports: [390 geometry](obora-390-geometry.json), [1440 geometry](obora-1440-geometry.json).

### 390×844

| Chrome | legacy macOS capture | shared-layout macOS capture |
|---|---|---|
| ![Chrome 390](obora-390-chrome.png) | ![macOS before 390](obora-390-before.png) | ![macOS shared 390](obora-390-after.png) |

### 1440×920

| Chrome | legacy macOS capture | shared-layout macOS capture |
|---|---|---|
| ![Chrome 1440](obora-1440-chrome.png) | ![macOS before 1440](obora-1440-before.png) | ![macOS shared 1440](obora-1440-after.png) |

Korean text is visible in the shared captures. The Korean labels remain on one line and the centered title/button/legal text is centered like Chrome. The shared painter deliberately paints the expanded model's input value (`mock email`); the static Chrome oracle's controlled input is empty. This is a model/runtime state difference visible beside the capture, not a geometry mismatch.

## dui site evidence (not a gate)

| Chrome index 1440×920 | shared-layout macOS index 1440×920 |
|---|---|
| ![Chrome site](site-index-1440-chrome.png) | ![macOS site](site-index-1440-after.png) |

The static-site capture is evidence only. The shared layout documentation still lists cascade proof and complete inline formatting as open gaps.

## Glyph coverage

`DuiAppKitRendererTests.SharedLayoutRendererTests/testCjkEmojiGlyphFallbackMeasurerAndPainter` covers `한국어 中文 😀` with an intentionally missing first family (`Dui Missing Family 31e6f42d, system-ui, sans-serif`). It asserts:

- measuring returns `missingGlyphs == 0` and positive width;
- painting through `SharedLayoutView` returns `paintedMissingGlyphCount == 0`;
- the painted bitmap contains non-background glyph pixels.

## Local check results on this branch

- `cd adapters/render-macos && swift test`: 40 tests, 0 failures.
- `python3 adapters/render-macos/tools/check_cells.py --renderer swiftui --cell 'style.width=length:px' --cell 'style.rowGap=length:px' --cell 'style.background=color'`: 3/3 pass.
- A full SwiftUI generated-cell sweep completed 495 passing cells out of 654 selected cells. The 159 failures are concentrated in unsupported/unresolved cells plus pre-existing generated-column mismatches such as border-width lengths; this sweep is included as a regression signal, not claimed as a pre-existing green suite.
- `npm run lint`: pass.
- `npm run format:check`: pass.
- `cargo test -p dui-layout --locked`: 28 passed, 0 failed.
- `cargo test --workspace --locked` on Boat VM `bx_84bywn4e`: pass (exit 0). The fork ran 1061 seconds and was stopped immediately afterward.
- `cargo clippy -p dui-layout --locked --all-targets --no-deps -- -D warnings`: blocked by pre-existing `too_many_arguments` warnings in the pre-existing `leaf` and `leaf_with_measure_insets` functions. Workspace clippy is additionally blocked by pre-existing `collapsible_if` warnings in `dui-core`.
