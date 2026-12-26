# Glyph placement and smoothing

The GPUI outline painter previously thickened text whenever the model
requested subpixel origins. A separate request for grayscale or hard
edges had no effect. The change keeps each fractional horizontal origin
and selects the fill independently. Default shaping, metrics, toolkit
mappings and comparison thresholds are unchanged.

## Captures

The [mobile](390x844/1x/compare.mp4) and [desktop](1440x920/1x/compare.mp4)
clips show short, end-truncated and middle-truncated lines. Each sequence
shows the frozen renderer, Core Text and the corrected renderer for one
second each. The corresponding [mobile](390x844/2x/compare.mp4) and
[desktop](1440x920/2x/compare.mp4) 2× clips use the same order. The
original PNGs beside them are the evidence used for measurement. The
three extra `layer-*.png` files in each folder show the middle case with
the original model metrics against CATextLayer.

On macOS SDK 26.5, the two Core Graphics settings are independent.
`ink.swift` uses CTLineDraw with subpixel positioning enabled and both
the permission and drawing flags set for smoothing and quantization.
For the paired grayscale test both smoothing and quantization are off.
The measured CTFrame origin supplies a 29 pt baseline in the frame
diagnostic. The model uses that ascent and the measured descent divided
by the font size, with metric rounding disabled. No image enters the model.

Across 12 cases at this baseline, excess ink went from 15.15–18.68%
to 0.70–2.05%. Every case improved in total ink. Pixels differing by
more than two channel levels fell from 64,370 to 42,580. The existing
neighborhood comparison at 24 fell from 14 to zero. These are counts
across the windows, with no cropping or alignment adjustment.

All 168 render reports matched between revisions, including boxes,
retained text and advances. All 132 controls were PNG-byte-identical.
The 36 changed images combine subpixel placement with grayscale (with
and without measured frame metrics) or hard edges. Before the change
these matched the placement-only images exactly. Afterwards the gray
images have intermediate edge values and the hard images have none.
A separate Rust outline test checks an origin at 4 + 1/16 pixels and
coverage of a known area. The mobile and desktop controls also distinguish
exact from quarter-pixel placement with the same gray fill.

## Open differences

* CATextLayer's `allowsFontSubpixelQuantization` sets the corresponding
  CGContext permission and defaults to false. The mapper emits
  `glyphPlacement=subpixel` for false and `auto` for true on macOS and
  iOS. It supplies no smoothing or baseline fact. The original truncation
  host leaves this permission at its default. Its eight end and middle
  pictures match the probe's explicit false cases byte for byte.
* The `both` cases combine the two model settings with the original
  metrics. Against CATextLayer, the count at two channel levels fell
  from 82,940 to 76,261, while neighborhood differences **rose** from
  16,484 to 16,812. The ink centroid still sits 0.62–1.22 device pixels
  above the layer's. Substituting the CTFrame baseline puts it 0.37–0.80
  pixels below. Neither is evidence for an exact layer baseline.
* The [separate five-face probe](baseline.txt) estimates baseline by
  comparing short text with a known Core Text origin. At 2×, the
  difference from raw font ascent varies by face. The model can express
  measured ascent and descent overrides. The layer font binding does
  not supply the effective line metrics. The current `free` placement
  uses quarter pixels on both axes and `subpixel` uses an exact column
  and whole row. An independent fractional baseline with exact columns
  needs an explicit decision about model and host facts. No synthetic
  offset or platform-specific default was added.
* All glyph counts and the short and end advances agree. Both revisions
  exceed Core Text's middle advance by 0.0205078125 pt at 390 and
  0.013671875 pt at 1440, at both scales. The strict advance check exits
  nonzero for these four cases. No coverage status changes.

## Replay

The frozen revision is `efddfbea10d9d1578abcc4a59f40ce582cf59c87`.
The tested code is `3963b41aeb953f95213c62856e95321d1ab39d00`.
Build each revision's locked `adapters/render-gpui/tools/draw-models`
and pass their absolute binary paths as BEFORE and AFTER. From the
repository root on macOS run

```sh
E=.github/pr-evidence/glyph-placement
O=$(mktemp -d)
mkdir "$O/sdk" "$O/models" "$O/before" "$O/after"
xcrun --sdk macosx swiftc "$E/ink.swift" -o "$O/ink"
"$O/ink" "$O/sdk"
node "$E/models.mjs" "$E/expanded" "$O"
DUI_DRAW_BOXES=1 "$BEFORE" "$O/before.tsv"
DUI_DRAW_BOXES=1 "$AFTER" "$O/after.tsv"
node "$E/check.mjs" "$O"
```

The expanded controls come from the existing macOS truncation host.
Only the named diagnostic declarations and the short-text control vary.
[Ink comparisons](ink.tsv) record black area in pixel units, the mass
ratio, centroid deltas in device pixels and the two unchanged pixel
counts. [Controls](controls.tsv) record advances, partially covered
pixels, the horizontal centroid difference with and without exact
placement, and vertical centroids. The script writes both tables before
reporting the outstanding SDK advance differences.
