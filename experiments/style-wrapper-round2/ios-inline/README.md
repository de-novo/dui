# iOS inline text

`experiments/style-wrapper-round2/ios/Probe.swift` draws `Text.concatenated` / `attributed-text` as an `HStack` of `Text` views and a `UIStackView` of `UILabel`s. That pair moves with stack alignment. It does not lay out one paragraph, so it cannot show run order inside a line, weight, color, bidi, or a wrap.

This directory renders each case as one SwiftUI `Text` built with `+`, and one `UILabel` whose `attributedText` is one `NSAttributedString`. The registry is unchanged. `plan.mjs` compiles it, extracts `Text.concatenated`, and lowers to `attributed-text`.

## Host

Apple M1 Pro, arm64. macOS 26.5.2 (25F84). Xcode 26.6 (17F113). A fresh iPhone 17 simulator, iOS 26.5 (`com.apple.CoreSimulator.SimRuntime.iOS-26-5`, created as `dui-ios-inline-acc0024e`, UDID `4E4840A6-86E4-4573-A2C5-21FBA0B64584`). The process locale was `ko_KR` and was left as found. SwiftUI locale is `en_US`, Dynamic Type is large, and the color scheme is light. `UIScreen.main.scale` was 3. Bitmaps use render scale 1, so one point is one pixel. `simctl spawn` printed `IOSurfaceClientSetSurfaceNotify failed e00002c7`. The PNGs are the requested point size at scale 1. The owned simulator was shut down and deleted.

Viewports are 390×844 (329,160 pixels) and 1440×920 (1,324,800 pixels), background `#ffffff`. Each arm was rendered twice. Pass `a` and pass `b` are byte-identical on every row, both arms. The region is the top-left 360×300 (108,000 pixels). A mismatch is the max absolute RGB channel difference. A pixel counts above 20 when that difference is greater than 20. Nonblank means any channel is below 250. Every differing pixel in the table sits inside the region, and the 1440 counts equal the 390 counts.

The font is the simulator SF face at 28 pt. No font file is pinned. UIKit sets `UIFont.systemFont(ofSize:weight:)` on each run. SwiftUI sets `.system(size:weight:)` on each `Text` before `+`.

## Inputs

`runs` and `direction` are the neutral fields. Color and weight travel inside each run, so they survive extract and lower. `fontSize`, `origin`, and `width` are diagnosed as platform-specific and are absent from `plan.fields`. The candidate copies those three from `fixed`, which is the authored paint context taken before any plan edit. The reference reads `sourceDeclaration.values` only.

That paint context is the prior iOS inline row: origin `(8, 8)`, 28 pt, wine `#921c36`, navy `#123a73`. The third run uses green `#1f7a4d` from the same palette. The old box was 140 points wide. The bidi line needs 320 and the wrap needs 120, so width is per case.

SwiftUI places one concatenated `Text` in a frame of that width, with `.multilineTextAlignment(.leading)`, `.lineLimit(nil)`, and `.environment(\.layoutDirection, ...)`. UIKit uses one label, `numberOfLines = 0`, `lineBreakMode = .byWordWrapping`, and a paragraph style whose `baseWritingDirection` and alignment follow `plan.fields.direction`. Each capture recorded `labelCount` 1 and `stackCount` 0.

Core Text line metrics are recorded beside the bitmap. For UIKit they describe the attributed string assigned to the label. For SwiftUI they describe the same construction applied to the source string. That SwiftUI figure is a prediction. It is not a baseline read from `ImageRenderer`. Captured PNGs are not translated. `alignedGlyphDiagnostic` in [evidence/results.json](evidence/results.json) is that unused shift.

Registry losses on the trace are `inline-view-limit` (SwiftUI) and `attachment-metrics` (UIKit). This fixture has no inline view and no `NSTextAttachment`, so those two losses are named and not pixel-tested.

## Rows

Fifteen scored rows, zero empty renders. Six rows have a candidate-versus-reference count above 20 that exceeds the reference repeat: `bidi-rtl`, `wrap`, and `plan-only-runs`, at both widths. The repeat count is 0 everywhere.

| Case | Width | Nonblank SwiftUI / UIKit | delta > 20 | What the pixels show |
|---|---:|---:|---:|---|
| order-ltr | 140 | 479 / 479 | 0 | Bold wine `가` then regular navy `W`. Centroids x=21.2 and x=44.7. Max channel delta 1 on 267 pixels |
| order-reversed | 140 | 479 / 479 | 0 | Regular navy `W` then bold wine `가`. Centroids x=20.7 and x=47.2 |
| weight-color | 140 | 491 / 492 | 0 | Same glyph order as order-ltr. `가` is regular navy (101 px) and `W` is bold wine (217 / 218 px). Max channel delta 1 |
| bidi-ltr | 320 | 1,819 / 1,822 | 0 | `Hello ` navy, `שלום ` bold wine, `한글` green, one band. Hebrew sits between Latin and Korean. Max channel delta 1 |
| bidi-rtl | 320 | 1,833 / 1,812 | 3,145 | Same runs, direction `rtl`. Max channel delta 237 |
| wrap | 120 | 2,467 / 2,461 | 867 | Four bands on both. Max channel delta 224 |
| plan-only-runs | 140 | 479 / 479 | 704 | Source runs stay `가` then `W`. Plan runs are reversed after lower |

Ink bounds on the four single-line LTR rows match exactly, including a delta of 1. First-line ink is a 26×50 rect at `(8, 12)` for both order rows, and a 25×50 rect at `(9, 12)` for weight-color.

`가` has the same 24.2 pt advance at regular and bold. Bold wine `가` covers 152 pixels and regular navy `가` covers 101. `W` advances 26.2 pt at regular (124 navy pixels) and 27.4 pt at bold (217 wine pixels). Order, weight, and color each move the ink.

## Direction

On `bidi-ltr` both arms draw one line, ink 188×25 at `(9, 12)`. Core Text places `Hello ` at x=0 (68.2 pt), `שלום` at x=68.2 (66.7 pt), and `한글` at x=140.8 (48.4 pt), inside the 320 pt box. The Hebrew letters are visually reversed inside that run. Suggested line width is 189.3 pt. The first baseline is 27 pt from the control top, viewport y=35, ascent 26.66, descent 6.75. The line box top is the control origin y=8. Both bitmaps start their ink at y=12.

On `bidi-rtl` the UILabel paragraph is right-to-left and right-aligned. Core Text starts the line at x=130.7 inside the 320 pt box. Visual order is `한글`, `שלום`, `Hello`, and the ink rect is 188×25 at `(139, 12)`. SwiftUI `Text.+` keeps the LTR order and the left edge: ink 187×25 at `(10, 12)`, centroids navy x=38.9, wine x=107.4, green x=173.3, against UIKit navy x=295.9, wine x=224.2, green x=162.3. The Core Text prediction of the source string does show the RTL line. The SwiftUI bitmap does not follow it. `layoutDirection` on the concatenated `Text` does not set the base writing direction.

The raw count is 3,145 pixels above 20, max 237. Aligning the ink origins needs a shift of x=129 and still leaves 2,567 pixels above 20. The PNGs were not moved.

## Wrap

The logical runs are `가나다 ` (bold wine), `Hello ` (regular navy), `שלום ` (bold wine), and `라마` (regular green), in a 120 pt width. Both bitmaps have four horizontal ink bands.

Core Text, and the UILabel bitmap, break as:

1. `가나다` plus its space, baseline 27, width 78.6
2. `Hello `, baseline 62, width 68.2
3. `שלום`, the following space, and `라`, baseline 96, width 96.8
4. `마`, baseline 131, width 24.2

The SwiftUI bitmap keeps `라마` together on the fourth line. Its ink is 72×126 at `(8, 12)`. The UILabel ink is 97×125 at `(8, 13)`, which is the 96.8 pt third line. Green ink is 253 pixels centered at x=32.9 on SwiftUI and 215 pixels centered at x=45.8 on UIKit. A diagnostic shift of y=1 leaves 959 pixels above 20. The line break is the difference. The first-line baseline numbers still agree. The bitmap ink tops differ by one pixel on this row only.

## Plan-only mutation

`plan-only-runs` is `order-ltr` after `compile` → `extract` → `lower`. The trace then reverses `plan.fields.runs` and leaves `sourceDeclaration.values`, `fact.fields`, and `fixed` in place. Direction stays `ltr`.

The SwiftUI PNG sha256 equals `order-ltr` at both widths. At 390 it is `bac0403bb901738a575a7347e12eb9a5d1830fe63a925002a868f12a99cedbbc`. At 1440 it is `f55cab790b71bd54bc240d1b9d3f0716caa163003e6800966b21ce2692e401c4`. Pixel delta against that sibling is 0.

The UILabel PNG sha256 equals `order-reversed` at both widths. At 390 it is `4265dc99244016d1cf04de78017143c671841b40c9bf2cbb7fd38cd5bcc82b7f`. At 1440 it is `428674accde823b7ac6372ace4d3a6ea2d641daff81f333b8c43536df3e09d15`. Against the unmutated UILabel sibling the count above 20 is 704. The candidate read the reversed runs, including their colors and weights.

## Scale

`scale2` redraws `order-ltr` at scale 2 on the 390×844 viewport. Both PNGs are 780×1688. Pass `a` matches pass `b` with delta 0 on both arms. SwiftUI versus UILabel at that scale is 569 pixels above 20, max 237, out of 1,316,640. The scale-1 pair for the same case is 0 pixels above 20. The scale-2 bitmap is not compared with the scale-1 bitmap.

## Files

[390 plate](evidence/plate-flow.inline-390.png) · [1440 plate](evidence/plate-flow.inline-1440.png)

Plates are the top-left 360×180 of the unshifted bitmap. Columns are SwiftUI `Text.+`, the `UILabel`, and the raw delta. Red is a channel delta above 20. Blue is a delta from 1 through 20.

[scores](evidence/results.json) · [plan](evidence/plan.json) · [renders](evidence/renders.json) · [environment](evidence/environment.txt)

From the repo root, with Xcode’s iOS simulator available:

```sh
python3 scripts/ios_simulator.py ios-inline -- experiments/style-wrapper-round2/ios-inline/capture.sh
swiftc -O experiments/style-wrapper-round2/ios-inline/score.swift -o /tmp/ios-inline-score
/tmp/ios-inline-score experiments/style-wrapper-round2/ios-inline/evidence experiments/style-wrapper-round2/ios-inline/evidence
```

`capture.sh` writes `evidence/plan.json`, compiles `Probe.swift` for the iOS 18 simulator target, and runs it on the fresh simulator. Scoring uses AppKit on the Mac and does not boot a simulator.
