# Apple metric lengths

This opt-in macOS check covers six model lengths. It uses AppKit Auto Layout,
Core Animation and SwiftUI offscreen. Only the AppKit and Core Animation
controls contribute metric equivalences to the macOS column. These
measurements make no iOS or device claim.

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

## Alignment dimensions

The whole-tree reader already kept a fixed Auto Layout dimension as a
constraint when the element had alignment insets. The single-element reader
used to write a physical width and height. Both now use the same decision.
The [source model](../../../docs/en/source-model.md) already expresses
alignment sizes as `edgeConstraint` rules. Layout expands that rectangle by
the optical insets once. A physical `NSView.frame` remains a frame.

The original `exceptions.tsv` and the GPUI captures in `before/` preserve
the failure at cd183d219. The 96×64 alignment rectangle yielded a 96×64
frame instead of 110×70, differing by 1,556 pixels at 1× and 6,224 at 2×.
The same SDK controls must now match exactly in `after.tsv`.

The additional sizing run compares two position anchors plus two dimensions
to four position anchors, including each zero, omission and doubled inset.
RTL controls pin physical left and right so the same pixels test the reversed
start and end mapping. Every matched measurement reuses its verified four-edge
image. The physical frame controls have their own SDK pictures. The four
lossless clips show the physical frame, alignment, prior failure, SDK result,
corrected GPUI result and each pair of inset controls. `frames.tsv` identifies
every source frame by its decoded RGBA hash.

## Excluded control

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

## Registry replay

The generated per-cell checks use the pinned SDK samples and draw fresh GPUI
models. Both filters (`alignment` and `copies`) verify the entire set and
select which findings to report. A filtered run cannot update the ledger.

```sh
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host appkit-values --metric-lengths --tool path/to/draw-models
```

Use `--proofs` on a complete run to update only the Apple metric variant.
All four viewport and scale combinations are required for each cell. Any
missing font or metric glyph in a positive control, a failed rejection of
the negative controls, or a fixed-dimension mismatch stops publication.
The 60 findings are equivalent lengths. The original dp observations and
the excluded corner comparisons receive no additional credit.
