# Apple metric lengths

This opt-in macOS check covers six model lengths. It uses AppKit Auto Layout,
Core Animation and SwiftUI offscreen. It changes no product code, verdicts or
support matrix. It makes no iOS or device claim.

## Positive controls

| SDK source | Original values in points | Model properties |
| --- | --- | --- |
| `NSView.alignmentRectInsets` | top 4, left 6, bottom 2, right 8 | `opticalInsetTop`, `opticalInsetStart`, `opticalInsetBottom`, `opticalInsetEnd` in LTR |
| `CAReplicatorLayer.instanceTransform` | x 32, y 6 | `repeatedCopyOffsetX`, `repeatedCopyOffsetY` |

The arguments follow the existing image-aligned and copies-moved cases. For
each component the SDK also measures zero and twice the original amount,
holding its peers fixed. A 2 to 3 point bottom change moves only one pixel at
1× and failed the existing visibility check. Doubling every amount gives a
visible control with the same check.

AppKit anchors all four edges of a flipped control's alignment rectangle.
The host checks the solved view against both alignment conversion methods.
Only the anchors and edge inputs reach the converter. The SDK paints the
solved frame. QuartzCore repeats the tile four times with one translation.
The report retains the final instance's box by element ID. The host checks
that box using the SDK affine transform, and CARenderer draws every instance.

At 390×844 and 1440×920, each at 1× and 2×, the 56 full RGBA images match
exactly along with all reported element frames. For each length the checker
also deletes its declaration entirely and requires the zero control's pixels
and layout. It measures both missing-face and missing-glyph rejections in
every group and viewport. AppKit loads Droid Sans Fallback from the repository
for the process and resolves 18 pt on the root and 23 pt on the child. The
diagnostic uses the actual renderer metrics for ch, ex, cap, ic, lh and their
root equivalents. It requires exact restoration of both amounts in every
unit, including boxes, text, font reports and pixels. That gives 60 distinct
cells, 240 viewport results and 480 restored draws.

## Excluded controls

The fresh SDK run also records two failures in `exceptions.tsv`. Each row
compares every RGBA pixel. It also gives the SDK ink bounds and the model
frame in points. The regression check pins these observations separately.
Neither earns metric credit.

* With leading and top anchors plus fixed width and height constraints,
  AppKit expands the 96×64 alignment rectangle to 110×70. The converted
  model sets width and height on the frame, which stays 96×64. This differs
  by 1,556 pixels at 1× and 6,224 at 2× on each viewport.
* The macOS SwiftUI test uses the dimensions of corners-least with a
  transparent surrounding rounded rectangle. ImageRenderer and GPUI agree
  on the 48×32 tile's location. The original 6 pt minimum differs by 52
  pixels at 1× and 100 at 2×. The 12 pt and zero minimum cases differ too.
  The rectangular clip with no concentric declaration matches exactly.
  The existing UIKit results stay separate.

## Replay

Run from the repository root with the native map Wasm and draw-models built
from the same checkout. Use a macOS 26 SDK with Metal for fresh captures.

```sh
npm run build:native-map
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --bin draw-models
bash .github/pr-evidence/apple-metrics/replay.sh path/to/draw-models
```

Adding `--recorded` reuses the SDK captures and still draws every GPUI model.
For just the archived evidence and native conversion checks use
`node --test .github/pr-evidence/apple-metrics/inputs.test.mts`.
