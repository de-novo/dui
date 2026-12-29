# Explicit interline gaps in AppKit

This offscreen macOS 26.5 comparison uses a bundled face with zero
intrinsic leading. It tests the model's numeric `fontLeading` in
isolation. The [TextKit reference](Lines.swift) turns off font leading
and uses the paragraph style’s `lineSpacing` to set the gap between
lines. The [model](scenes.mts) receives the same gap as the `leading`
field of an AppKit font fact. The existing Rust converter writes a
length. This is a comparison of spacing and rendering, with no claim
that a paragraph setter is extracted as a font fact.

## Independent measurements

TextKit 1 lays out three lines with Droid Sans Fallback at 23 pt. It
records the three baselines from its line fragments before painting.
The model receives the face, frame, text and requested gap. The SDK
coordinates and pixels are available only to the comparison.

| Gap | Baselines in points | Distance between lines |
| --- | --- | --- |
| Omitted | 24, 54, 84 | 30 |
| 8 pt | 24, 62, 100 | 38 |
| 16 pt | 24, 70, 116 | 46 |

The [direct comparisons](sources.tsv) match all 12 text images and
their baselines at 390×844 and 1440×920, each at 1× and 2×. Each host
draws three times. The [80 equivalent draws](scores.tsv) cover both
nonzero gaps in ch, ex, cap, ic, lh and their root-relative units.
The basis comes from the omitted GPUI report at 23 pt locally and
18 pt at the root. Both gaps must leave those measurements unchanged.
A negative control uses the local ideographic advance for a root-relative
length and must change the picture.

The [checker](check.mts) requires an exact full-frame RGBA match with
no issues, equal boxes and text reports, and the exact omitted tree after
removing the single declaration. Both omission and replacement with the
other gap change at least 1,711 marks under the shared visibility test.
This evidence leaves system-font leading and SwiftUI text styles open.
It does not replace the [failed system-font checks](../apple-inheritance/leading.tsv)
or register anything in the shared ledger.

## Further controls

- The six native table rows and GPUI boxes have the same geometry.
  The detached AppKit row backgrounds are inset and rounded. The
  explicit color differs from GPUI in 2,076 pixels at 1× and 8,124
  pixels at 2×, with both colors and both viewport sizes. Only the
  omitted pictures agree. No explicit stripe color earns credit.
- [SwiftUI ImageRenderer](Glass.swift) returns identical bytes for
  red glass, blue glass, untinted glass and the gradient alone. This
  host cannot establish a tint effect.

Run `bash .github/pr-evidence/apple-lines/replay.sh /path/to/draw-models`
from the root with the matching native-map WebAssembly available. The
replay rebuilds the detached SDK hosts and compares both tables and
all 64 images. It decodes every frame of the four clips. Each alternates
AppKit with GPUI, first for the omitted, 8 pt and 16 pt gaps, then for
omitted, blue and pink stripes.
