# iOS SwiftUI reference and UIKit replay

SwiftUI is the reference. UIKit replays the same frozen fixture from the neutral plan produced by `experiments/platform-style-rules`. Each case extracts a SwiftUI read key and lowers it to a UIKit draw operation. The SwiftUI arm reads `authored` and `fact.source.operation`. The UIKit arm reads `plan.operation` and `plan.fields`. Paint the registry drops stays on `authored`.

The manifest was frozen before this capture. `capture.sh` regenerates the plan and stops if it differs from `frozen-plan.json`. Frozen plan SHA-256 is `3ef714212adccb456656e0ee8630e2780e4d923d542b72d63cd91df011b5405f`.

36 cases cover the 16 registry meanings, including a negative twin for each meaning and one plan-only control for `style.default` and for `length.resolve`. Viewports are 390×844 and 1440×920 at scale 1, on white `#ffffff`. Each arm was rendered twice. Whole frames are 329,160 and 1,324,800 pixels. The region is the top-left 360×300 (108,000 pixels). Mismatch is the max absolute RGB channel difference. A pixel counts as above 20 when that difference is greater than 20. Nonblank means any channel is below 250. `candidateExceedsReferenceRepeat` is true when the UIKit-versus-SwiftUI count of pixels above 20 is greater than the SwiftUI pass-a versus pass-b count. That repeat count is 0 on every row, and the UIKit pass-a versus pass-b count is also 0.

Captured on an M1 Pro, arm64, macOS 26.5.2 (25F84), Xcode 26.6 (17F113), a fresh iPhone 17 simulator, iOS 26.5 (`com.apple.CoreSimulator.SimRuntime.iOS-26-5`, UDID `8AA76CAE-1E0D-4BFA-A835-AB37AEDCA4D3`). `simctl spawn` printed `IOSurfaceClientSetSurfaceNotify failed e00002c7`. The PNGs were still written at scale 1 and the expected pixel sizes. The first grid render also printed a `CFBundleDevelopmentRegion` warning. The owned simulator was shut down and deleted. `dui-screen-reference` was left shut down.

ImageRenderer, scale 1, no proposed size, is the SwiftUI backend for stacks, grid, text, image, overlay, style, length, and paint. List, scroll, text field, button, and navigation use a hosting view plus `layer.render`, because ImageRenderer draws a placeholder or nothing for those. `drawHierarchy` is black under `simctl spawn` and was not used. `layer.render` ignores `CALayer.zPosition`, so the UIKit paint handler also reorders subviews by the plan depth. The 0-delta paint rows measure that subview order against SwiftUI `.zIndex`. They do not measure `zPosition` compositing.

All 72 case/viewport records met their fixture assertions. In 32 records the pixel difference exceeds the reference repeat. 28 of those are real pixel disagreements on text, controls, lists, and navigation. The other 4 are the two plan-only controls at both widths, which are required to diverge.

For every row except navigation, the 1440 whole-frame and region counts equal the 390 counts below. Differing pixels sit inside the 360×300 region.

| Case | Meaning | Nonblank SwiftUI / UIKit | delta > 20 | What the check measured |
|---|---|---:|---:|---|
| flow-block-spacing | flow.block | 3,520 / 3,520 | 0 | Gap of 14 is white, then orange |
| flow-block-touch | flow.block | 3,520 / 3,520 | 0 | Spacing 0 puts orange in that gap |
| flow-inline-ltr | flow.inline | 479 / 533 | 232 | Both inks start at x=8. Wine and navy counts pass. Glyph rasters differ |
| flow-inline-rtl | flow.inline | 487 / 574 | 359 | Both inks start at x=97. The pair moved to the trailing edge |
| layout-axis-horizontal | layout.axis | 2,332 / 2,332 | 0 | Narrow orange is to the right |
| layout-axis-vertical | layout.axis | 2,332 / 2,332 | 0 | Narrow orange is below |
| layout-grid-span2 | layout.grid | 3,200 / 3,200 | 0 | Item d fills the first two tracks |
| layout-grid-span1 | layout.grid | 2,560 / 2,560 | 0 | A one-track span leaves the next cell white |
| layout-overlay-positive | layout.overlay | 14,400 / 14,400 | 0 | Child at parent origin plus (24, 16) |
| layout-overlay-negative | layout.overlay | 15,072 / 15,072 | 0 | Child offset (−24, −16) hangs outside |
| text-run-wrap | text.run | 2,367 / 2,367 | 778 | Both wrap to 3 bands inside width 160. Glyph shapes differ |
| text-run-single | text.run | 313 / 313 | 0 | "Maple" stays one band |
| image-fit-cover | image.fit | 2,304 / 2,304 | 0 | 48×48 cover is navy, including the leading edge |
| image-fit-contain | image.fit | 1,152 / 1,152 | 24 | Top sample is white and the leading sample is orange. 24 edge pixels differ, max delta 29 |
| control-edit-value | control.edit | 675 / 686 | 167 | Both fields read text Oak and placeholder Species |
| control-edit-hint | control.edit | 811 / 860 | 131 | Both fields read an empty value and placeholder Species |
| control-action-disabled | control.action | 1,873 / 272 | 1,710 | Both observe enabled false. Bordered SwiftUI chrome is heavier than `UIButton` |
| control-action-enabled | control.action | 1,873 / 333 | 1,879 | Both observe enabled true |
| list-before | list.items | 1,127 / 777 | 1,397 | Observed order k1, k2 |
| list-after | list.items | 1,629 / 1,183 | 1,901 | Observed order k0, k1, k2 |
| list-reversed | list.items | 1,142 / 777 | 1,418 | Observed order k2, k1 |
| scroll-offset | scroll.axis | 2,160 / 2,160 | 0 | Offset 52 shows white then orange |
| scroll-rest | scroll.axis | 2,160 / 2,160 | 0 | Offset 0 shows navy |
| nav-pushed | navigation.destination | 282,360 / 329,131 | 46,951 | Both traces are root, detail and the visible screen is detail |
| nav-back | navigation.destination | 303,420 / 329,160 | 26,045 | Both traces are root, detail, root and the visible screen is root |
| nav-root | navigation.destination | 303,420 / 329,160 | 26,045 | Both traces are root. The argument oak does not push |
| style-winner-padding-background | style.winner | 2,520 / 2,520 | 0 | Padding is navy, content is orange |
| style-winner-background-padding | style.winner | 648 / 648 | 0 | The same corner is white |
| style-default-inherit | style.default | 1,152 / 1,152 | 0 | `@Environment(\.probeInk)` reads supplied `#123a73` |
| style-default-initial | style.default | 1,152 / 1,152 | 0 | The same key reads its default `#000000` |
| style-default-plan-only | style.default | 1,152 / 1,152 | 1,152 | Source stays supplied navy. Plan policy `initial` paints black |
| length-percent | length.resolve | 4,320 / 4,320 | 0 | Proposal 180 × 1/2 resolves to 90. x=110 is white |
| length-point | length.resolve | 3,680 / 3,680 | 0 | A 50-point frame does not read the proposal. x=86 is white |
| length-plan-only | length.resolve | 4,320 / 3,680 | 640 | Source stays the GeometryReader fraction (90). Plan unit `pt` paints 50 |
| paint-order-blue-front | paint.order | 5,800 / 5,800 | 0 | The overlap sample is navy |
| paint-order-red-front | paint.order | 5,800 / 5,800 | 0 | The overlap sample is orange |

## style.default and length.resolve

These two meanings are scored from the probes below. A preselected swatch and a shared width helper are not the oracle.

`ProbeInkKey.defaultValue` is `#000000`. `InkReader` paints `@Environment(\.probeInk)` and records that string. The inherit source attaches `.environment(\.probeInk, inheritedValue)`. The initial source attaches nothing. ImageRenderer is the backend. On the inherit row the recorded read is `#123a73` with `supplied` true. On the initial row the recorded read is `#000000` with `supplied` false. UIKit `resolve-trait` reads `plan.fields.policy` and paints `inheritedValue` or `authored.initial`. It does not read the environment key.

`style-default-plan-only` keeps the inherit source fact (`policy` inherit, `inheritedValue` `#123a73`) and, after lowering, changes only `plan.fields.policy` to `initial`. SwiftUI still reads `#123a73`. UIKit paints `#000000`. All 1,152 swatch pixels differ (48×24), max channel delta 115. That divergence is the control.

The percent source is a `GeometryReader` whose frame proposes the frozen 180-point parent width. The child width is `proxy.size.width * (value / 100)` inside that reader. ImageRenderer recorded `proposed` 180 and `resolved` 90. The sample at x=110, past the 90-point end, is white, so the proposal was the parent frame and not the viewport. UIKit `constrain-points` does its own multiply from `plan.fields` and recorded the same 180 and 90. The point source is `.frame(width: value)` and records `proposed` as `not-read` and `resolved` 50. UIKit records the same for unit `pt`.

`length-plan-only` keeps the percent source and, after lowering, changes only `plan.fields.unit` to `pt`. SwiftUI still records GeometryReader, proposed 180, resolved 90. UIKit records `not-read` and resolved 50. The 640 pixels above 20 are the 40×16 points between those widths.

## Navigation, lists, and text

SwiftUI `Text` is not a `UILabel`. The navigation probe puts a clear 4×4 marker on the mounted screen and reads that marker from the top view controller of the `UINavigationController` SwiftUI installed (`scope` `navigation-top`). The script drives push and pop. Each trace step is the marker that was mounted after that step. The pushed row's final labels are `["oak"]`. The back and root rows' final labels are `["ROOT"]`. UIKit appends its trace from `topViewController.title`.

The semantic checks pass and the pixels do not. At 390 the pushed SwiftUI frame has 282,360 nonblank pixels, which is a 120-point white band (390×120 = 46,800) above the navy destination. UIKit paints navy from the top and has 329,131 nonblank pixels. The 360×300 region has 41,911 pixels above 20 at both widths. The whole frame has 46,951 pixels above 20 at 390 and 216,151 at 1440. Root and back leave the same SwiftUI white band over the paper color: 26,045 pixels above 20 at 390 and 138,545 at 1440, with 22,625 of them inside the region at both widths. UIKit's root fill is the full frame.

List order is the sequence of `KeyMarker.makeUIView` calls on the SwiftUI side and the cell `accessibilityIdentifier` read back after `reloadData` on the UIKit side. The three frozen orders match. Row chrome does not: SwiftUI `List` on iOS 26 is a collection view, and the UIKit arm is a plain `UITableView`.

Inline direction is a horizontal run stack on both arms. `Text` concatenation ignored `layoutDirection` in an earlier spike, so this fixture moves the pair by stack alignment. It does not score bidi reordering of strong RTL characters. The wrapped sentence agrees on band count and nonblank count and disagrees on 778 glyph pixels. The single word agrees on every pixel.

## Overlay regression

The overlay geometry is the previous pilot: parent (28, 18) 160×90 `#e7e1d6`, child (24, 16) 36×20 `#921c36`, and the sign-flipped child. Both viewports still have 0 differing pixels, including differences of 1. Nonblank is 14,400 and 15,072. That is the same result as the pilot. Width, height, and color still do not survive lowering.

## Fixed inputs

Light color scheme, Dynamic Type large, locale `en_US`, scale 1, background `#ffffff`. The font is the simulator SF face at the stated point size. No font file is pinned. The image asset is an 80×40 PNG, left 10 px `#c4521a`, remainder `#123a73`, embedded on the case. List row height 36. Text width 160. Parent width for percent 180. `ProbeInkKey` default and the initial color are `#000000`. Scroll inset adjustment is `never`.

## Not covered

- flow.block: margin collapse, adaptive spacing, constraint priorities, weight distribution
- flow.inline: anonymous boxes, inline-view limit, attachment metrics, bidi reordering, and the stack substitute for `Text` concatenation
- layout.axis: flex basis and shrink, layout priority, distribution, weighted measurement
- layout.grid: track sizing beyond the frozen tracks, lazy track policy, custom layout callback
- layout.overlay: size proposal, constraints, and width, height, and color dropped by lowering
- text.run: dynamic type, opsz, fallback fonts, font features, identical line-break positions
- image.fit: resizability beyond content mode, asset scale other than 1x, unspecified height
- control.edit: focus, IME, environment style, native insets, user-agent chrome
- control.action: role and style, configuration insets, touch target. The action is recorded and not invoked
- list.items: markers, cell-reuse recycling, separators as a scored pixel feature, offscreen realization
- scroll.axis: safe area, bounce, adjusted insets, nested clipping
- navigation.destination: history, bound-path versus imperative animation, interactive pop
- style.winner: origin, layer, and specificity, selector ranking, declarations other than padding and background
- style.default: environment scope beyond this view, trait scope, properties other than color. `ProbeInkKey` is a fixture key, not the system color environment
- length.resolve: constraint priority, em, rem, and viewport units, parent negotiation beyond the frozen 180-point width. The point twin does not read a proposal
- paint.order: context isolation. `layer.render` ignores `CALayer.zPosition`; the UIKit handler also reorders subviews

## Plates and scores

Each plate stacks the cases of one meaning. Columns are SwiftUI, the UIKit replay, and the diff. The crop is the top-left 240×180. Red is a channel delta above 20. Blue is a delta from 1 through 20.

[flow.block 390](evidence/plate-flow.block-390.png) · [1440](evidence/plate-flow.block-1440.png)
[flow.inline 390](evidence/plate-flow.inline-390.png) · [1440](evidence/plate-flow.inline-1440.png)
[layout.axis 390](evidence/plate-layout.axis-390.png) · [1440](evidence/plate-layout.axis-1440.png)
[layout.grid 390](evidence/plate-layout.grid-390.png) · [1440](evidence/plate-layout.grid-1440.png)
[layout.overlay 390](evidence/plate-layout.overlay-390.png) · [1440](evidence/plate-layout.overlay-1440.png)
[text.run 390](evidence/plate-text.run-390.png) · [1440](evidence/plate-text.run-1440.png)
[image.fit 390](evidence/plate-image.fit-390.png) · [1440](evidence/plate-image.fit-1440.png)
[control.edit 390](evidence/plate-control.edit-390.png) · [1440](evidence/plate-control.edit-1440.png)
[control.action 390](evidence/plate-control.action-390.png) · [1440](evidence/plate-control.action-1440.png)
[list.items 390](evidence/plate-list.items-390.png) · [1440](evidence/plate-list.items-1440.png)
[scroll.axis 390](evidence/plate-scroll.axis-390.png) · [1440](evidence/plate-scroll.axis-1440.png)
[navigation.destination 390](evidence/plate-navigation.destination-390.png) · [1440](evidence/plate-navigation.destination-1440.png)
[style.winner 390](evidence/plate-style.winner-390.png) · [1440](evidence/plate-style.winner-1440.png)
[style.default 390](evidence/plate-style.default-390.png) · [1440](evidence/plate-style.default-1440.png)
[length.resolve 390](evidence/plate-length.resolve-390.png) · [1440](evidence/plate-length.resolve-1440.png)
[paint.order 390](evidence/plate-paint.order-390.png) · [1440](evidence/plate-paint.order-1440.png)

[scores](evidence/results.json) · [plan](evidence/plan.json) · [renders](evidence/renders.json)

`results.json` SHA-256 is `6b103f9d1c539fab6f605716a5d0004458ca127018c15b12d8731574aa0d1376`.

From the repo root, with Xcode’s iOS simulator available:

```sh
python3 scripts/ios_simulator.py style-wrapper-round2 -- experiments/style-wrapper-round2/ios/capture.sh
swiftc -O experiments/style-wrapper-round2/ios/score.swift -o /tmp/style-wrapper-round2-score
/tmp/style-wrapper-round2-score experiments/style-wrapper-round2/ios/evidence experiments/style-wrapper-round2/ios/evidence
```

`capture.sh` checks the frozen plan, compiles `Probe.swift` for the iOS 18 simulator target, and runs it on the fresh simulator. Scoring uses AppKit on the Mac and does not boot a simulator.
