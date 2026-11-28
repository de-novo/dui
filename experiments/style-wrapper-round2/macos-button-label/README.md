# Button label ink for `control.action`

Owned directory: `experiments/style-wrapper-round2/macos-button-label`. The live registry was read and not edited. `experiments/style-wrapper-round2/macos-hosted/` and the other experiments were not changed.

The hosted capture of this meaning recorded a measured-match on the counter swatch. Opaque nonblank pixels inside the button frame were 0 on SwiftUI and 0 on AppKit, and the label “Go” was not in the bitmap. This run captures the button label. It does not replace that evidence.

## Host

Apple M1 Pro, arm64. macOS 26.5.2 (25F84). Xcode 26.6 (17F113). Swift 6.3.3 (swiftlang-6.3.3.1.3). SDK MacOSX 26.5. Locale `ko-KR` (`Locale.current.identifier(.bcp47)`). Languages `["ko-KR"]`. Process appearance `NSAppearanceNameDarkAqua`, left as the user had it. `NSScreen.main` is `{{0, 0}, {1728, 1117}}` at `backingScaleFactor` 2.

Logical viewports are 390×844 and 1440×920. Pixel sizes are 780×1688 (1,316,640 pixels) and 2880×1840 (5,299,200 pixels). Bitmap row 0 is the visual top (`topPixelMatchesNavy` true, `bottomOriginMatchesNavy` false, `rowZeroIsTop` true). Every scored anchor matched `png-row-0`.

The process activation policy was `.accessory`. Each `ProbeWindow` is borderless, parked at `(-4000, -4000)`, visible, and not key. `intersectsDesktop` is false. Capture is `NSView.cacheDisplay(in:to:)` of that owned content view, then premultiplied alpha flattened onto white. `desktopCapture` is false. `screenCapture` is false. No simulator. No Boat.

Every owned window was ordered out and closed. `windowsLeft` is 0 and `windowsLeftDetail` is empty.

A mismatch is a max RGB channel absolute difference above 20. Nonblank is any channel below 250. Glyph ink is a pixel inside the measured button whose channels are all below 140. Contrast is a pixel whose max channel distance from the bezel sample is above 30. The bezel sample is the button’s horizontal midpoint, 6 pixels below its top. Pass `b` repeats pass `a`. The same decision and the same `deltaOver20` were measured at 390 and at 1440. On every scored row the full-frame `deltaOver20` equals the crop `deltaOver20`. Pass `a` and pass `b` are byte-identical (`deltaOver20` 0, equal sha256).

## Columns

| Column | sha256 |
| --- | --- |
| `macos-swiftui` | `5b25642745d2639dfd33b8d3a9edd6c5fe11b920efc69fbb08a4d1c90d909b25` |
| `appkit` | `67065f066288023955815978fbd82f26ff22785797701123d3f53c99f0918d9f` |

Plan sha256 `04368dac61f342e96e64419168c4a7776eaa9d3c26218d4d6d893ddbd3b3a221`. Results sha256 `6373facf907c9cdd174e71dd2c5cb86e03e895ee052ab0aaf6a7162ddfab5848`. Both are in [evidence/hashes.txt](evidence/hashes.txt). Scorer failures: 0. Rows: 8. Boundaries: 6.

## Inputs

SwiftUI reads `sourceDeclaration.values` and draws a generic `Button` with no `buttonStyle` and no counter swatch. There is no `NSButton` in that hierarchy (`nsButtonCount` 0). AppKit reads `plan.fields` and draws an `NSButton` with `bezelStyle` `.rounded` (raw 1), type `.momentaryPushIn`, font `.AppleSystemUIFont` 13, `wantsLayer` false on the button and on the flipped root, then `sizeToFit`. The origin stays in `fixed` at `{x: 16, y: 16}`. The action string `submit` is recorded. It is not an AppKit selector. The selector is `ActionTarget.fire`.

The plan is `compile().extract` / `lower` from `experiments/platform-style-rules/registry.mjs`. Extract keeps `label`, `enabled`, and `action`. `platformFields` is empty. Both platforms emit `check-platform-semantics`.

Loss, quoted from the registry: SwiftUI “Button label, role, and button style are separate from the action closure. A disabled button still occupies its proposed size.” AppKit “Bezel style, image position, and content insets change the hit bounds. The action is a target and selector.”

The crop is the top-left 200×80 points, 400×160 pixels, 64,000 pixels at scale 2. It contains the measured button and no marker.

Scored windows set `window.appearance` to aqua so the label is dark. The system-appearance boundary leaves the appearance unset.

## Scope

| Item | Count |
| --- | ---: |
| Meaning | 1 (`control.action`) |
| Scored cases | 4 |
| Boundaries | 3 |
| Viewports | 2 |
| Passes | 2 |
| Raw frame PNGs | 56 |
| Plates | 12 |
| Marker-free label crops | 36 |
| Whole-frame deltas | 8 |
| PNG files | 112 |
| Hash lines | 116 |
| Scorer failures | 0 |

Verdicts: measured-behavior 4, plan-only-diverged 4, pressed-differs 2, appearance-loss 2, cell-draw-loss 2.

## Positive — measured-behavior

Enabled label `Go`, action `submit`. The bitmap is taken at rest. The click is sent after the bitmap.

SwiftUI hosts `NSHostingView<ActionRoot>`, `KeyViewProxy`, and `_FocusRingView`. The measured control is `KeyViewProxy` at `{{16, 16}, {41.5, 24}}`. The click is `mouseDown`/`mouseUp` through `window.sendEvent` at that control. Clicks become 1. Glyph pixels inside the button are 222. Nonblank is 3876 of area 3984. Contrast against the bezel is 289. Bezel sample `(235, 235, 235)`. Glyph box is `{x: 57, y: 47, width: 33, height: 19}`.

AppKit measures `{{16, 16}, {42, 24}}`. `performClick` after the bitmap makes clicks 1. Glyph pixels are 222. Nonblank is 3924 of area 4032. Contrast is 289. Bezel sample `(235, 235, 235)`. Glyph box is `{x: 58, y: 47, width: 33, height: 19}`.

Crop `deltaOver20` is 230, `deltaOver0` is 397, max delta 192. Full-frame `deltaOver20` is 230 (1,316,640 pixels at 390, 5,299,200 at 1440). The buttons are the same label with a half-point width difference and a 1-pixel glyph shift. This is not a measured-match.

| Width | SwiftUI sha256 | AppKit sha256 |
| --- | --- | --- |
| 390 | `a1e7cbbfdd3e52a0fa42ec356f6802fdd3e6cc3dc9f86538f7cce597b54b3c34` | `2f65731367d761114e80c0e81781371e9bd5fa988c7d37a1545b882060f2ca16` |
| 1440 | `c095f0d8d77d70929748df4c228341a832bf4cb8fea1a31760c29dfebfd708b0` | `c17c32b85a1413d3e2312777e88eb3b4a5423f3fb1ff8db6a09ace562a3abe0c` |

Cause: SwiftUI Button “Go” glyph 222 inside 41×24 at `{{16, 16}, {41.5, 24}}`. AppKit NSButton “Go” glyph 222 inside 42×24. Clicks 1 and 1 after the bitmap. Crop `deltaOver20` 230. Full-frame `deltaOver20` 230.

Marker-free crops: [evidence/label-crop-swiftui-positive-390.png](evidence/label-crop-swiftui-positive-390.png), [evidence/label-crop-appkit-positive-390.png](evidence/label-crop-appkit-positive-390.png), [evidence/label-crop-delta-positive-390.png](evidence/label-crop-delta-positive-390.png). Whole frame: [evidence/delta-whole-positive-390.png](evidence/delta-whole-positive-390.png), [evidence/delta-whole-positive-1440.png](evidence/delta-whole-positive-1440.png).

## Disabled — measured-behavior

Same label and action, `enabled` false. Enabled clicks are 1 and disabled clicks are 0 on both engines.

A disabled SwiftUI `Button` is not in the key view loop. Hosted classes are `NSHostingView<ActionRoot>` and `_FocusRingView` only. The proxy check expects 0 and observes 0. The control check observes `_FocusRingView` at `{{16, 16}, {41.5, 24}}`. The click is sent to that focus ring and the counter stays 0. The summary method string still says `KeyViewProxy sendEvent`. The class list and the control check are the measurement.

Dark glyph pixels are 0 and 0. The gray label is contrast ink: nonblank 3856 (SwiftUI) and 3904 (AppKit), contrast 223 and 223, bezel sample `(245, 245, 245)` on both. Separation from the enabled button is `deltaOver20` 304 on each engine (crop, 64,000 pixels), max delta 146. The enabled bezel `(235, 235, 235)` and the disabled bezel `(245, 245, 245)` differ by 10, so that bezel body is outside the mismatch threshold. The 304 pixels are the label shade.

SwiftUI versus AppKit on this row: crop and full-frame `deltaOver20` 151, max delta 60. AppKit frame is `{{16, 16}, {42, 24}}`. `performClick` on the disabled button does not fire.

| Width | SwiftUI sha256 | AppKit sha256 |
| --- | --- | --- |
| 390 | `6c352025bb930ab4fe5645ec79468d70412ed9c992fbe8ad2cd7b79bc0e05927` | `4e459f01b9c01e5087c26dec20810b8015cc379b0bb8563bce614bca2e504b11` |
| 1440 | `c939e1b32bf2d73e0c7387e855f0e28cbc423bd3ee7160d50e5251aff5804bab` | `676ededc7bd2fd382e57248a46e3f5442d4cddc0873a6f6a741986c6aa97623d` |

Cause: Enabled clicks 1 and disabled clicks 0 on both engines. Disabled nonblank inside the button is SwiftUI 3856 and AppKit 3904; dark glyph pixels are 0 and 0. Contrast against the bezel sample is 223 and 223. Separation from the enabled button is 304 and 304.

Crops: [evidence/label-crop-swiftui-disabled-390.png](evidence/label-crop-swiftui-disabled-390.png), [evidence/label-crop-appkit-disabled-390.png](evidence/label-crop-appkit-disabled-390.png), [evidence/label-crop-delta-disabled-390.png](evidence/label-crop-delta-disabled-390.png). Whole frame: [evidence/delta-whole-disabled-390.png](evidence/delta-whole-disabled-390.png), [evidence/delta-whole-disabled-1440.png](evidence/delta-whole-disabled-1440.png).

![control.action at 390](evidence/plate-control.action-390.png)

![control.action at 1440](evidence/plate-control.action-1440.png)

The plate rows are positive and disabled. Columns are SwiftUI, AppKit, and delta. Delta is red where the channel gap is above 20, blue where it is above 0, and white where it is 0.

## Plan-only label — plan-only-diverged

The source declaration stays `Go` / enabled true / `submit`. After lower, only `plan.fields.label` is set to `Halt`.

SwiftUI stays on the positive bitmap. Full-frame `deltaOver20` against the positive source is 0. Sha256 matches the positive source at both widths (`a1e7cbbf…` at 390, `c095f0d8…` at 1440). Clicks are 1. Label observed is `Go`. Glyph 222.

AppKit title is `Halt`, frame `{{16, 16}, {49, 24}}`, clicks 1, glyph 313, nonblank 4596, contrast 404, bezel `(235, 235, 235)`, glyph box `{x: 58, y: 47, width: 46, height: 19}`. Against the positive AppKit button, crop and full-frame `deltaOver20` are 501, max delta 199.

The pair (this row’s SwiftUI against this row’s AppKit) has crop and full-frame `deltaOver20` 457, max delta 199.

| Width | Source sha256 | Matches positive | Candidate sha256 |
| --- | --- | --- | --- |
| 390 | `a1e7cbbfdd3e52a0fa42ec356f6802fdd3e6cc3dc9f86538f7cce597b54b3c34` | yes | `1f0a72e1ee1e0438a32342a76ce399921cac4f8889c48dd8a15c4c86dfc7eb40` |
| 1440 | `c095f0d8d77d70929748df4c228341a832bf4cb8fea1a31760c29dfebfd708b0` | yes | `0e2a7f8632def7c2a919d2c3435a70a58801ee13d39d9835f5fc5c6dbb3904a5` |

Cause: Source stayed “Go” enabled true clicks 1, full-frame `deltaOver20` 0 against the positive source. Candidate became “Halt” enabled true clicks 1, crop `deltaOver20` 501 and full-frame `deltaOver20` 501 against the positive candidate.

Crops: [evidence/label-crop-swiftui-plan-label-390.png](evidence/label-crop-swiftui-plan-label-390.png), [evidence/label-crop-appkit-plan-label-390.png](evidence/label-crop-appkit-plan-label-390.png), [evidence/label-crop-delta-plan-label-390.png](evidence/label-crop-delta-plan-label-390.png). Whole frame: [evidence/delta-whole-plan-label-390.png](evidence/delta-whole-plan-label-390.png), [evidence/delta-whole-plan-label-1440.png](evidence/delta-whole-plan-label-1440.png).

![plan-label at 390](evidence/plate-plan-label-390.png)

![plan-label at 1440](evidence/plate-plan-label-1440.png)

## Plan-only enabled — plan-only-diverged

The source declaration stays `Go` / enabled true. After lower, only `plan.fields.enabled` is set to false.

SwiftUI stays on the positive bitmap. Full-frame `deltaOver20` against the positive source is 0. Sha256 matches the positive source at both widths. Clicks are 1. Glyph 222.

AppKit is `Go`, enabled false, clicks 0, glyph 0, nonblank 3904, contrast 223, bezel `(245, 245, 245)`, frame `{{16, 16}, {42, 24}}`. Its sha256 equals the disabled AppKit bitmap (`4e459f01…` at 390, `676ededc…` at 1440). Against the positive AppKit button, crop and full-frame `deltaOver20` are 304, max delta 146.

The pair has crop and full-frame `deltaOver20` 315, max delta 206.

Cause: Source stayed “Go” enabled true clicks 1, full-frame `deltaOver20` 0 against the positive source. Candidate became “Go” enabled false clicks 0, crop `deltaOver20` 304 and full-frame `deltaOver20` 304 against the positive candidate.

Crops: [evidence/label-crop-swiftui-plan-enabled-390.png](evidence/label-crop-swiftui-plan-enabled-390.png), [evidence/label-crop-appkit-plan-enabled-390.png](evidence/label-crop-appkit-plan-enabled-390.png), [evidence/label-crop-delta-plan-enabled-390.png](evidence/label-crop-delta-plan-enabled-390.png). Whole frame: [evidence/delta-whole-plan-enabled-390.png](evidence/delta-whole-plan-enabled-390.png), [evidence/delta-whole-plan-enabled-1440.png](evidence/delta-whole-plan-enabled-1440.png).

![plan-enabled at 390](evidence/plate-plan-enabled-390.png)

![plan-enabled at 1440](evidence/plate-plan-enabled-1440.png)

## Pressed — pressed-differs

Rest versus pressed, both engines, aqua, same `Go` button. Repeat stable. Crop `deltaOver20` equals full-frame `deltaOver20`: SwiftUI 3531, AppKit 3579. `deltaOver0` is 3892 and 3940. Max delta is 23. Pressed glyph pixels are 238 and 238. Contrast is 389. Bezel sample `(212, 212, 212)` on both, from `(235, 235, 235)` at rest. Nonblank stays 3876 and 3924. The glyph boxes stay `{x: 57, y: 47, width: 33, height: 19}` and `{x: 58, y: 47, width: 33, height: 19}`.

The SwiftUI bitmap is taken after `mouseDown` and before `mouseUp` (`pressed=mouseDown sent, mouseUp not yet sent`). `mouseUp` is sent after the capture, and the recorded click count of 1 is that later `mouseUp`. The click check forces pass on this boundary, and its expected field stays 1. AppKit sets `isHighlighted` and does not call `performClick`. The counter stays 0. That check also forces pass; its expected field stays 1 and its observed value is 0.

Cause: Rest versus pressed crop `deltaOver20` is SwiftUI 3531 and AppKit 3579. Full-frame 3531 and 3579. Pressed glyph pixels 238 and 238. Repeat stable. SwiftUI holds `mouseDown` across the capture. AppKit sets `isHighlighted` and does not send the action.

![pressed at 390](evidence/plate-pressed-390.png)

![pressed at 1440](evidence/plate-pressed-1440.png)

Rows are SwiftUI and AppKit. Columns are rest, pressed, and delta.

## System appearance — appearance-loss

`window.appearance` is left unset. Effective appearance is `NSAppearanceNameDarkAqua` on both engines, the same name as the process. Repeat stable.

Glyph pixels are 0 and 0. Nonblank inside the measured button is 0 and 0. Contrast is 0. Bezel sample `(255, 255, 255)`. The first nonblank anchor is `(255, 255, 255)` at `(0, 0)` because the scan finds nothing under 250. Aqua rest glyphs are 222 and 222. Crop `deltaOver20` from the aqua rest is 328 and 328. The aqua bezel `(235, 235, 235)` is 20 away from white, so the mismatch rule (above 20) does not count that bezel. The 328 pixels are the darker label. The control itself is absent from the bitmap: nonblank 0 over the measured rectangle.

Clicks under that blank paint are 1 and 1. SwiftUI still has a `KeyViewProxy` at `{{16, 16}, {41.5, 24}}`, and `sendEvent` increments the counter. AppKit `performClick` increments the counter. The action trace does not depend on the label pixels.

Cause: Process appearance `NSAppearanceNameDarkAqua`. System-appearance glyph pixels are SwiftUI 0 and AppKit 0; nonblank inside the measured button is 0 and 0. Aqua rest glyphs are 222 and 222. Crop delta from aqua is 328 and 328. Clicks under the blank paint are 1 and 1. Repeat stable.

Crops: [evidence/label-crop-swiftui-system-appearance-390.png](evidence/label-crop-swiftui-system-appearance-390.png), [evidence/label-crop-appkit-system-appearance-390.png](evidence/label-crop-appkit-system-appearance-390.png), [evidence/label-crop-delta-system-appearance-390.png](evidence/label-crop-delta-system-appearance-390.png).

![system appearance at 390](evidence/plate-system-appearance-390.png)

![system appearance at 1440](evidence/plate-system-appearance-1440.png)

Rows are SwiftUI and AppKit. Columns are aqua, system, and delta.

## Cell draw — cell-draw-loss

One `NSButton` titled `Go`, aqua appearance, `sizeToFit` to 42×24. `NSCell.draw(withFrame:in:)` runs before the button joins a window. That bitmap is the button bounds at scale 2: 84×48 pixels, 32 bits per pixel. It is saved with `representation(using: .png)` and reloaded before compositing. The scored cell frame is that PNG blitted onto a white full frame at `{16, 16}`. `wantsLayer` is set false only after that PNG, for the later window `cacheDisplay` of the same button. The action is not sent on either side. Clicks stay 0. Repeat stable. The same numbers were measured at 390 and at 1440.

Window `cacheDisplay`: glyph 222, nonblank 3924, contrast 289, bezel `(235, 235, 235)`, glyph box `{x: 58, y: 47, width: 33, height: 19}`.

Cell composite: glyph 299, nonblank 3913, contrast 343, bezel sample `(235, 235, 235)`, glyph box `{x: 85, y: 32, width: 31, height: 21}`. The button pixel origin is `(32, 32)` and the cell is 84×48, so that box sits on the top-right of the cell and is shorter than the window’s 19-pixel-tall “Go”. The title is clipped. It is not a blank cell.

Crop `deltaOver20` is 652. Full-frame `deltaOver20` is 652. `deltaOver0` is 4243. Max delta is 255.

Cause: `NSCell.draw` glyph 299 versus the same `NSButton`’s `cacheDisplay` glyph 222. Crop `deltaOver20` 652. Full-frame `deltaOver20` 652. The cell was drawn before the button joined a window and composited at the fixed origin. Repeat stable.

Crops: [evidence/label-crop-window-cell-draw-390.png](evidence/label-crop-window-cell-draw-390.png), [evidence/label-crop-cell-cell-draw-390.png](evidence/label-crop-cell-cell-draw-390.png), [evidence/label-crop-delta-cell-draw-390.png](evidence/label-crop-delta-cell-draw-390.png).

![cell draw at 390](evidence/plate-cell-draw-390.png)

![cell draw at 1440](evidence/plate-cell-draw-1440.png)

Columns are window, cell, and delta.

## Capture record

| Case | Decision | Crop `deltaOver20` | Full-frame `deltaOver20` |
| --- | --- | ---: | ---: |
| positive | measured-behavior | 230 | 230 |
| disabled | measured-behavior | 151 | 151 |
| plan-label | plan-only-diverged | 457 | 457 |
| plan-enabled | plan-only-diverged | 315 | 315 |
| pressed, SwiftUI / AppKit | pressed-differs | 3531 / 3579 | 3531 / 3579 |
| system appearance, SwiftUI / AppKit | appearance-loss | 328 / 328 | not scored |
| cell draw | cell-draw-loss | 652 | 652 |

Raw frames are `evidence/swiftui-control.action-<id>-<width>-<pass>.png` and `evidence/appkit-control.action-...`. The cell pair is `evidence/window-control.action-cell-draw-...` and `evidence/cell-control.action-cell-draw-...`. Rows, checks, and surfaces are in [evidence/results.json](evidence/results.json) and [evidence/renders.json](evidence/renders.json).

## Run

`experiments/style-wrapper-round2/macos-button-label/run.sh` rebuilds this directory’s `evidence/` only. It exits unless the machine is arm64 and the CPU brand contains `Apple M1`. It does not boot a simulator, call Boat, or read the desktop.
