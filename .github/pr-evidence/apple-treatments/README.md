# Offscreen Apple controls, text and clipping

This opt-in comparison runs on macOS 26.5. It uses AppKit bitmaps and
SwiftUI ImageRenderer at 390×844 and 1440×920 points, each at 1× and 2×.
The hosts draw without a window. The [source table](sources.tsv) records
42 SDK pictures per view, each repeated three times. Of those, 23 have
corresponding GPUI draws. The other 19 are SDK observations only.
Across four views, 40 of 92 paired base images match and 52 differ.
The matching count includes omissions and indistinguishable controls.
It is separate from the equivalent-length comparisons below.

The tests exercise existing Rust conversion and rendering. This directory
does not change the product, platform verdicts or support matrix.

## What matched

SwiftUI clips a 240×200 pt panel of twelve 6×6 pt tiles with a circular
rounded rectangle. With a rectangular clip all twelve tiles show. With
40 pt and 88 pt corners, eight and four remain. The [model](scenes.mts)
clips descendants on both axes with an independent overflowClipRadius.
It has no border radius or background on the clipping panel. This tests
the source model directly. The SwiftUI clipShape modifier need not be
extracted as this property.

All **280 of 280** [comparisons](forms.tsv) match every RGBA byte.
There are 32 length units, clamp, a resolved token and explicit inheritance
at two radii and four combinations of viewport and scale. Each result
also restores the direct boxes, text report and font metrics with no open,
unresolved or unrenderable issues. The ten font-relative units use
GPUI's measurements for Droid Sans Fallback at 23 pt locally and 18 pt
at the root. Viewport and container lengths use the full-size parent.
These scenes cannot distinguish a container from an equal-sized viewport.

For ordinary lengths and clamp, removing the sole declaration gives
the exact omitted model. For tokens and inheritance the checker redraws
with just that declaration removed, keeping the token or parent value.
Both omission and replacement with the other radius change at least 144
visible marks. The shared threshold of 24 applies only to the visible
effect test. Equality always compares all four channels without tolerance.

The [solid panel](captures/390x844-1-solid-given.png) shows why the result
is limited to tile visibility. With continuous ink across the curve, all
eight rounded panels differ from GPUI, by 292–1,313 pixels. Rectangular
panels agree. Zero is indistinguishable from omission. No result here
establishes exact antialiasing, automatic radii or unresolved values.

## Repeatability

The first checkbox experiment drew NSButtonCell straight into the full
page. Repetition at 1440×920 and 2× changed one channel level at up to
36 pixels. The [discarded run](drift.tsv) records the affected counts and
RGBA SHA-256 prefixes. AppKit now draws the same cell at native scale in
a white 64 pt square, including 16 pt of space above and to the left.
The host places the whole square on the page without interpolation.
It never edits a pixel of the check. A ten-run trial at each scale was
stable. Every final comparison still covers the entire page.

## Controls that remain open

- **Checkboxes.** The [AppKit host](Controls.swift) sets the size on a
  checked NSButton with an empty title. The model supplies a position
  and lets Rust expand the control without supplying a measured size.
  Mini, small, regular and large measure 12, 14, 16 and 18 pt. Extra-large
  also measures 18 pt. The [box measurements](boxes.tsv)
  retain the mini check’s 0.5 pt downward offset and an extra 4 or 6 pt of
  outer width for an empty title. The check remains approximate and GPUI
  reports the explicit controlSize as unsupported. None of the 24 full
  checkbox draws match. Regular coincides with omission. A bordered
  SwiftUI button distinguishes large and extra-large, so the checkbox
  fallback cannot be generalized to every control.
- **Text.** TextKit 1 and GPUI both distinguish by-word and continuous
  underlines and strikes. Plain text matches. The decorated pictures
  differ, including a two-pixel difference for each underline at 1×.
  The positive baseline offset and letterpress look like omission in
  AppKit. The negative offset changes AppKit's draw and leaves GPUI's
  picture unchanged. The attributed-string inputs use the existing UIKit
  table to exercise the model. These are cross-platform diagnostics.
  They cannot verify iOS. No iOS host ran.
- **Layout.** Leading and trailing frame alignment exchange sides in RTL.
  The macOS frame rule consumes size and ignores alignment. The three
  scroll anchor pictures coincide in ImageRenderer. Both remain SDK-only.
- **Earlier controls.** The tests retain the [tick-side differences](../apple-safe/ticks.tsv)
  and the equal [glass spacing controls](../apple-proof/Surfaces.swift).
  Neither earns a finding.

## Replay

From the repository root, build the native-map WASM and draw-models
tools as for the other platform comparisons. Run the command below with
the path to draw-models. The replay uses a private Cargo target and the
locally cached dependencies, compiles the two SDK hosts, compares all
tables and captures, and verifies all decoded video frames.

```sh
bash .github/pr-evidence/apple-treatments/replay.sh /path/to/draw-models
```

The four clips alternate SDK and GPUI at two frames per second. In order,
the pairs show the three tile states, a solid 40 pt corner, mini and large
checkboxes, continuous underlining and by-word underlining.
