# style.default and length.resolve on this Mac

Owned directory: `experiments/style-wrapper-round2/macos-context`. The live registry was read and not edited. Adjacent experiments, production, docs, git, and issues were not changed.

The earlier macOS pilot painted a color it had already chosen, and its percent row painted only the parent. This run keeps those two meanings and gives each an independent native reference.

## Host

Apple M1 Pro, arm64. macOS 26.5.2 (25F84). Xcode 26.6 (17F113). Swift 6.3.3. SDK MacOSX 26.5. Locale `ko_KR`, recorded and not changed. `NSScreen.main.backingScaleFactor` is 2. Scored bitmaps use render scale 1, so one logical point is one pixel.

The process set `NSApplication` activation policy to accessory. `isActive` stayed false. No `NSWindow` was created, ordered, or made key. Auto Layout resolved with `layoutSubtreeIfNeeded` on the owned view. No simulator. No Boat.

Logical viewports are 390×844 (329,160 pixels) and 1440×920 (1,324,800 pixels). Each case is pass `a` and pass `b`. The crop is the top-left 360×300 (108,000 pixels). A mismatch is a max RGB channel absolute difference above 20. Nonblank is any channel below 250. On every scored row the full-frame count equals the crop count, and both repeats have `deltaOver0` 0.

## Scope

| Item | Count |
| --- | ---: |
| Meanings | 2 (`style.default`, `length.resolve`) |
| Cases | 10 |
| Viewports | 2 |
| Passes | 2 |
| Engines | 2 |
| Frame PNGs | 80 |
| Plates | 4 |
| Scored rows | 20 |
| Scorer failures | 0 |

Verdicts: measured-match 14, plan-only-diverged 4, unresolved-diagnostic 2.

SwiftUI `ImageRenderer` reads `sourceDeclaration.values`. AppKit reads `plan.fields` plus the geometry `extract` dropped into `fixed`. The plan is `compile().extract` / `lower` against the live columns. Parent discovery stays in `experiments/platform-style-rules/table.mjs`.

| Column | sha256 |
| --- | --- |
| `macos-swiftui` | `5b25642745d2639dfd33b8d3a9edd6c5fe11b920efc69fbb08a4d1c90d909b25` |
| `appkit` | `67065f066288023955815978fbd82f26ff22785797701123d3f53c99f0918d9f` |

Lowered draw names stay `resolve-appearance` and `constrain-points`. `NSAppearance.aqua` is set on the root and is not the ink carrier.

## style.default

`ProbeInkKey.defaultValue` is `#111111`. Each swatch is a `Swatch` with no color argument. It fills `@Environment(\.probeInk)`. The inherited swatch sets nothing. The sibling sets its own environment to `#c4492c`. A nested container sets `#2f6f4e`, and its child sets nothing.

AppKit does not paint `plan.fields` onto the leaf. An `InkNode` may declare a color. A painting leaf calls the same walk `draw` uses: self, then superviews, then the key default. The inherited leaf's `leafDeclaredFrom` is `none`.

| Case | Inherited | Sibling | Nested child | Walk for the inherited leaf |
| --- | --- | --- | --- | --- |
| `inherit-navy` | `#1f4e79` | `#c4492c` | `#2f6f4e` | `inherited → parent`, supplier `plan.fields.inheritedValue` |
| `inherit-mark` | `#921c36` | `#c4492c` | `#2f6f4e` | same walk, parent value changed |
| `initial` | `#111111` | `#c4492c` | `#2f6f4e` | `inherited → parent → viewport → initial`. Plan still holds `#1f4e79` and the walk does not use it |
| `plan-only` | SwiftUI `#1f4e79`, AppKit `#5b2a86` | `#c4492c` | `#2f6f4e` | source matches `inherit-navy`. After lower, only `plan.fields.inheritedValue` is `#5b2a86` |

Nonblank is 2,160 on both engines at both widths (three 36×20 swatches). Matching rows differ by 0. `plan-only` differs by 720, the inherited swatch, in the full frame and the crop. The sibling and the nested child stay put when the parent changes, and they stay put when only the plan value changes.

## length.resolve

A multiplier is used only when the authored unit is `multiplier` and the reference is `parent.widthAnchor`. SwiftUI puts a `GeometryReader` in the overlay of a frame set to that parent width. The child width is `proxy.size.width * value`. AppKit activates `child.widthAnchor.constraint(equalTo: parent.widthAnchor, multiplier:)`. A `pt` value is a separate `frame(width:)` and `constraint(equalToConstant:)`. It does not read the proposal, and its constraint's second item is not the parent.

`formulaWidth` is null on every length row. No percent was rewritten into a multiplier.

| Case | Parent | SwiftUI proposal → resolved | AppKit measured frame | Navy rect |
| --- | ---: | --- | --- | --- |
| `multiplier-w200` | 200×40 | 200 → 100 at both viewports | `(16, 16, 100, 16)`, multiplier 0.5, second item is the parent | 100×16 |
| `multiplier-w280` | 280×40 | 280 → 140 at both viewports | `(16, 16, 140, 16)` | 140×16 |
| `points-w200` | 200×40 | `not-read` → 50 | `(16, 16, 50, 16)`, `equalToConstant` 50 | 50×16 |
| `points-w280` | 280×40 | `not-read` → 50 | `(16, 16, 50, 16)` | 50×16 |
| `unresolved-percent` | 200×40 | `not-read` / `not-drawn` | no constraint, no child | navy count 0 |
| `plan-only` | 200×40 | source stays 200 → 100 | plan unit `pt` and value 50, measured 50. The leftover reference is still `parent.widthAnchor` and is not used as a multiplier | SwiftUI 100×16, AppKit 50×16 |

Nonblank is 8,000 for every 200-point parent and 11,200 for every 280-point parent, at both viewports. The x=130 sample is paper on the 200-point multiplier and navy on the 280-point multiplier, at 390 and at 1440. The 50-point constant stays paper just past x=66 on both parents. Child width follows the parent for the authored multiplier and stays 50 for the constant. It does not follow the viewport.

`unresolved-percent` keeps unit `%`, value 50, and reference `parent-content-width` in `plan.fields`. The diagnostic `unresolved-length` points at [plan.mjs:170](plan.mjs:170), fixture `unresolved-percent`. Both engines paint the paper parent and no navy child, so the row matches with delta 0. That match is the shared refusal. It is not a claim that 50% of the parent is the 100-point multiplier bar. The multiplier row's navy count is 1,600. The percent row's navy count is 0.

`length.resolve` `plan-only` keeps the GeometryReader source. SwiftUI stays on the `multiplier-w200` bitmap. AppKit paints 50 points. The difference is 800 pixels, the 50×16 strip between those widths, in the full frame and the crop.

## Plates

Columns are SwiftUI, AppKit, and delta. Red is a channel delta above 20. The crop is 360×300.

[style.default 390](evidence/plate-style.default-390.png) · [1440](evidence/plate-style.default-1440.png)

[length.resolve 390](evidence/plate-length.resolve-390.png) · [1440](evidence/plate-length.resolve-1440.png)

Rows, hashes, walks, and constraint records are in [evidence/results.json](evidence/results.json) and [evidence/renders.json](evidence/renders.json).

## Run

`experiments/style-wrapper-round2/macos-context/run.sh` rebuilds the plan, the PNGs, `renders.json`, `results.json`, and `hashes.txt`. It exits unless the machine is arm64 and the CPU brand contains `Apple M1`. It does not boot a simulator.
