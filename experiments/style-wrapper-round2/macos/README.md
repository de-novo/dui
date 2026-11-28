# macOS SwiftUI reference and AppKit replay

This fixture compares macOS SwiftUI with an AppKit replay of the lowered fields.

## Host

Apple M1 Pro, arm64. macOS 26.5.2 (25F84). Xcode 26.6 (17F113). Swift 6.3.3 (swiftlang-6.3.3.1.3). SDK MacOSX 26.5. Locale `ko_KR`, recorded and not changed. Appearance is SwiftUI `colorScheme` light and `NSAppearance.aqua`. `NSScreen.main.backingScaleFactor` is 2. Scored bitmaps use render scale 1, so one logical point is one pixel. The scale control is separate.

Logical viewports are 390×844 and 1440×920. Each case is repeated as pass `a` and pass `b`. Region for the scorer is the top-left 360×300. A mismatch is a max RGB channel absolute difference above 20. Nonblank is any channel below 250.

## Columns

The plan is `compile().extract` / `lower` against the live columns. Parent discovery stays in `experiments/platform-style-rules/table.mjs`. Source keys were not edited.

| Column | sha256 |
| --- | --- |
| `macos-swiftui` | `5b25642745d2639dfd33b8d3a9edd6c5fe11b920efc69fbb08a4d1c90d909b25` |
| `appkit` | `67065f066288023955815978fbd82f26ff22785797701123d3f53c99f0918d9f` |

Those hashes are also in [evidence/plan.json](evidence/plan.json) and [evidence/hashes.txt](evidence/hashes.txt).

## Inputs and capture path

SwiftUI `ImageRenderer` reads `sourceDeclaration.values`. AppKit reads `plan.fields` plus the fixed inputs the registry dropped. The reference is not rebuilt from the lowered fields.

AppKit bitmaps are a custom `NSView` `CGContext` traversal. They are not an `NSWindow` compositor, `cacheDisplay`, or a PDF. Navigation evidence is a simulated static selection on `NSSplitViewController`. It is not navigation history, a click, or a route object. `argumentsApplied` is false.

`evidence/render-only-control/` keeps a hash manifest for the earlier render-only run and four representative frames. Both renderers in that run consumed `plan.fields`. All 146 prior SwiftUI PNGs and all 146 prior AppKit PNGs are byte-identical to this independent run. The reference hash did not move.

A candidate-only mutation sets `plan.fields.spacing` from 12 to 48 on `flow.block/positive` and leaves `sourceDeclaration.values` at 12. At both widths the SwiftUI sha256 stays on the original reference and the AppKit sha256 changes. See [evidence/independence.json](evidence/independence.json).

| Width | SwiftUI sha256 (unchanged) | AppKit at spacing 12 | AppKit at spacing 48 |
| --- | --- | --- | --- |
| 390 | `17d927eddfe55cb96bc05005dd9e083c329b3665daabab0f683d0c66d2e84aff` | `99043dfdb43638e41f57a72d1ede00b0c35052b476e3af26dfbfbcd5e9d0311b` | `53ce2b69afc4aeabccb98b191679b9d379cff5b5558972b3a73c5798e0323074` |
| 1440 | `682f1e1f536e8898927205eb3274719032c2ebd3814907b8a2608f6fb79a0278` | `c119b6e03e038e5dd6aa6ceb6b99bbd344e75cf474e0e61ffff228cb19fb3259` | `1b69977572678b278b32bdbabca92552449c059c4abe2701ebf8f569d72b1b77` |

## How to read a row

`evidence/results.json` has one row per case per viewport, plus the scale control. Pass `a` and pass `b` matched on every scored row (`deltaOver20` 0 for both renderers). Verdicts below are the same at 390 and 1440. Geometry passes when the AppKit-versus-SwiftUI `deltaOver20` does not exceed the SwiftUI repeat. Text rows are reported raw. An origin-aligned delta is a post-hoc diagnostic, not a corrected replay and not a pass.

Plates are `evidence/plate-<meaning>-<width>.png` (SwiftUI, AppKit, delta). Raw PNGs are `swiftui-<meaning>-<id>-<width>-<pass>.png` and `appkit-...`.

## Rows

| Meaning | Cases | Oracle | Result |
| --- | --- | --- | --- |
| `flow.block` | positive spacing 12, negative −8 | geometry | measured-match. `VStack` / `NSStackView`. Ink 4608 and 4032 at (24, 20). |
| `flow.inline` | positive, reversed-runs, rtl | text | measured-text. `Text.concat` / `NSAttributedString.draw`. LTR raw `deltaOver20` 381, max 224. Aligned shift is y=4 and then `deltaOver20` 0, max 1. RTL raw `deltaOver20` 392. After a (−1, 4) shift, `deltaOver20` is still 173. |
| `layout.axis` | positive spacing 16, negative −10 | geometry | measured-match. `HStack` / horizontal `NSStackView` with alignment `.top`. Negative spacing leaves 30px of the 40px navy cell visible. |
| `layout.grid` | span 2, span 1 | geometry | measured-match. `Grid` / `NSGridView`. Ink 4000 and 2640 at (16, 16). |
| `layout.overlay` | positive, negative-origin, clipped-negative | geometry | measured-match. Clipped negative child ink is the 12×4 intersection. Negative origin keeps the child at (4, 2). |
| `layout.overlay` | unflipped-y | coordinate-negative | coordinate-control-disagreed. Same y numbers with `isFlipped` false. AppKit ink is at y=736 in the 844-tall bitmap and y=812 in the 920-tall bitmap. SwiftUI stays at y=18. |
| `layout.overlay` | scale2 | scale | scale-match. Pixel size 780×1688. `deltaOver20` 0 against itself. Not compared to the scale-1 buffer. |
| `text.run` | "Ag", "WW" | text | measured-text. `Text` / `NSTextField` `stringValue`. Raw `deltaOver20` 337 and 498, max 224. Aligned shift is (2, 4), then `deltaOver20` 0, max 1. The baseline gap is not accepted as a match. |
| `image.fit` | none | geometry | measured-mismatch. Both ink bounds are 32×24 at (18, 16). SwiftUI red 6×6 is at (18, 16). `NSImageView` `scaleNone` / `.alignTopLeft` puts that red at (18, 34). (19, 17) is red on SwiftUI and green (0, 170, 0) on AppKit. The bitmap is vertically flipped inside the image view. |
| `image.fit` | fill | reported | measured-reported. Both occupy 48×32. `scaleAxesIndependently` stretches. There is no aspect-fill crop. The same vertical flip is present. |
| `control.edit` | enabled, disabled | symbolic | symbolic. `stringValue` "Hi", placeholder "Name", `isEnabled` follows the case. IME and focus were not exercised. Pixels are not the oracle. |
| `control.action` | enabled, disabled | symbolic | symbolic. Title "Go", `isEnabled` follows the case, `actionInvoked` false. The action was not sent. |
| `list.items` | keys k1 then k2, reversed | symbolic | symbolic. `rect(ofRow:)` is (0, 10, 140, 22) then (0, 32, 140, 22). Delegate colors were composited at those rects. The table view itself did not draw offscreen. Identity and reuse are unverified. |
| `scroll.axis` | offset y=36, offset 0 | geometry | measured-mismatch because the SwiftUI bitmap is empty (`ink` 0). AppKit `NSScrollView` paints 80×36: rust at y=36, navy at y=0. This is an empty reference, not a measured disagreement between two painted scroll views. |
| `scroll.axis` | unflipped document | coordinate-negative | coordinate-control-failed. Both bitmaps are empty, so the flipped-coordinate convention was not observed. |
| `navigation.destination` | detail, other | symbolic | symbolic. Selection and `representedObject` are `detail` or `other`. Two split items. Arguments `{id:7}` are not applied. Pixels are not the oracle. |
| `style.winner` | padding then background, reverse | reported | measured-reported. SwiftUI grows a wrapper (60×44, or content at (26, 26)). AppKit's last setter keeps one 40×24 view at (16, 16) and does not nest wrappers. The disagreement is the declared loss. |
| `style.default` | inherit, initial | geometry | measured-match of the resolved color, navy `#1f4e79` or ink `#111111`. AppKit paints that resolved value. `NSAppearance` does not carry the inherited color. |
| `length.resolve` | 50% | unsupported | unsupported. Parent 200×40 only. `formulaWidth` is null. Matching pixels are the unresolved parent, not a 50% child. A multiplier was not used as a percentage. |
| `length.resolve` | 50pt | geometry | measured-match. `NSLayoutConstraint.constant` width 50. Navy ink is 50×16 at (16, 16). |
| `paint.order` | front on top, depths swapped | geometry | measured-match. Later subviews are above earlier ones. `CALayer.zPosition` was not used. (60, 50) is rust when the front view is above and navy when the depths swap. |

## Unverified or unsupported

- Scroll position under `ImageRenderer`. The SwiftUI scroll bitmaps are empty. The offset was not relabeled as a clipped stack.
- Unflipped scroll document. Both sides are blank, so that negative control failed.
- `NSImageView` vertical orientation versus SwiftUI `Image`. `none` fails the geometry threshold. Fill is reported, not a match.
- No aspect-fill or crop on `NSImageView.imageScaling`.
- Percent lengths. `View.frame` and `NSLayoutConstraint.constant` are points.
- Modifier chain versus a single AppKit setter. Measured and reported as a disagreement.
- Button action, focus ring, and IME.
- List cell identity, reuse, and table chrome.
- Route arguments, click activation, back-stack, and any navigation history.
- Safe area and scroller chrome.
- Text baseline. The aligned glyph delta is diagnostic only.
- RTL `Text.concat` still disagrees after the origin shift. "한" may use a fallback font. The font was not retuned after the scores.
- Window compositing and AppKit navigation history. The bitmap path and the selection evidence are labeled separately from both.

Run `experiments/style-wrapper-round2/macos/run.sh` to regenerate the plan, the PNGs, `renders.json`, `results.json`, and `hashes.txt`. It does not boot a simulator.
