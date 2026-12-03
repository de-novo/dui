# iOS shared-layout evidence for PR 719

Issue: #717. Renderer: SwiftUI hosting a UIKit exact-position canvas. Expanded models were produced with the real-screen harness on 2026-12-04 and laid out with `dui layout-boxes --measurer adapters/render-macos/.build/debug/dui-coretext-measurer`. Captures are iPhone 14 Simulator screenshots at 390×844 logical points (1170×2532 pixels at scale 3).

## Obora login gate

| viewport | compared | x within 2px | y within 2px | width within 2px | height within 2px | all axes within 2px |
|---|---:|---:|---:|---:|---:|---:|
| 390×844 | 25/25 | 100.0% | 100.0% | 100.0% | 100.0% | 100.0% |

Report: [390 geometry](obora-390-geometry.json). The exported iOS shared-layout frame file also has the same 29 rows and coordinates as the `dui layout-boxes` output.

| Chrome | legacy iOS capture | shared-layout iOS capture |
|---|---|---|
| ![Chrome 390](obora-390-chrome.png) | ![iOS before 390](obora-390-before.png) | ![iOS shared 390](obora-390-after.png) |

Korean text is visible in the shared capture. The Korean labels remain on one line and the centered title/button/legal text is centered like Chrome. The shared painter deliberately paints the expanded model's input value (`mock email`); the static Chrome oracle's controlled input is empty. This is a model/runtime state difference visible beside the capture, not a geometry mismatch.

## dui site evidence (not a gate)

| Chrome index 390×844 | shared-layout iOS index 390×844 |
|---|---|
| ![Chrome site](site-index-390-chrome.png) | ![iOS site](site-index-390-after.png) |

The static-site capture is evidence only. The shared layout documentation still lists cascade proof and complete inline formatting as open gaps.

## Glyph coverage and font environment

`python3 adapters/render-ios/tools/test_glyph_coverage.py` covers `한국어 中文 😀` with an intentionally missing first family (`Dui Missing Family 31e6f42d, system-ui, sans-serif`). It asserts:

- measuring returns `missingGlyphs == 0` and positive width, height, and ascent;
- painting returns `paintedMissingGlyphs == 0`;
- the painted capture contains non-background glyph pixels.

The probe also exposes the platform font-environment difference instead of hiding it. For the same 24px probe at 360px available width, the iOS Simulator measured width `141.44916801452638`, height `30`, ascent `22.86`; the macOS measurer measured the same width and height with ascent `23.203125`. iOS and macOS share the Core Text implementation but use UIKit and AppKit system font environments respectively, so cross-platform pixel equality is not claimed.

## Local check results on this branch

- `python3 adapters/render-ios/tools/prove.py`: 3 passed, 0 failed.
- `python3 adapters/render-ios/tools/test_round1.py`: pass.
- `python3 adapters/render-ios/tools/test_color_scheme.py`: pass.
- `python3 adapters/render-ios/tools/test_glyph_coverage.py`: pass.
- `python3 adapters/render-ios/tools/check.py --cell style.width=length:px --cell style.height=length:px --cell style.background=color`: 3 passed, 0 failed.
- `cd adapters/render-ios/validator && cargo test --locked`: pass.
- `cd adapters/render-macos && swift test`: 40 tests, 0 failures.
- `cargo test -p dui-layout --locked`: 28 passed, 0 failed.
- `npm run lint`: pass.
- `npm run format:check`: pass.
- `cargo test --workspace --locked` on Boat VM `bx_qa96qp2b`: pass. The exact head, test count, runtime, and stop state are recorded in the PR body because this evidence document can be followed by docs-only commits that do not affect Cargo inputs.
