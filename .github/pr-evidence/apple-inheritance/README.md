# AppKit alignment and inherited placement

This offscreen macOS check compares independently supplied model inputs
with AppKit Auto Layout. Core Animation paints the solved views as solid
rectangles with `CARenderer`. No window, device or simulator is involved.
The host sets the values directly. Only the model uses `inherit`. These
are unregistered model comparisons, with no source extraction claim.

## Results

Each of 276 SDK pictures was captured three times, at 390×844 or
1440×920 and 1× or 2×. Each full image and every reported frame must
match. The [checker](check.mts) moves one value to the parent and
replaces the declaration on each affected child with `inherit`. The
parent keeps that value when the child declaration is removed. For
each of two explicit settings it compares both draws against the direct
and omitted controls, including boxes, text and font reports.

| Group | Pairs | Smallest omission effect | Smallest alternate effect |
| --- | ---: | ---: | ---: |
| Alignment rectangles, both writing directions | 128 | 218 | 218 |
| Content priorities and position | 40 | 958 | 958 |
| Physical frames, both writing directions | 64 | 0 | 0 |

All 232 [pairs](scores.tsv) matched, including the 64 ineffective controls.
Only 168 pairs pass the visibility requirement of more than eight marks.
At the parent revision `ccd715b87`, five of the nine inherited forms
tested here still lack GPUI picture proof. They are `opticalInsetTop`,
`opticalInsetStart`, `edgeConstraint`, `contentHuggingX` and
`contentResistanceX`. The opposite insets and vertical priorities already
have evidence from other hosts.

## Controls

- The [existing alignment host](../apple-metrics/reference.swift) tests
  four anchors and two anchors with two fixed dimensions. It measures
  each physical inset at its original amount (4, 6, 2, 8 pt in top,
  left, bottom, right order), twice that amount and zero. The physical
  left and right insets exchange logical sides under RTL. For a plain
  physical frame, the same declarations leave the drawing unchanged.
  All these references must reproduce the existing SDK archive.
- [Placement.swift](Placement.swift) uses two views with an intrinsic size
  of 80×24 pt, transposed for the vertical checks. The transparent content
  retains that size when the colored view changes. Constraints ask for
  120 pt at priorities 300 and 500 or 40 pt at 500 and 700. The views
  hug at 400, 600 or AppKit's default 250, and resist compression at 600,
  400 or the default 750. The three outcomes are distinct on both axes.
  A separate position control moves from the original frame at (0, 0)
  to (32, 40) and (64, 72). Only AppKit sees its [solved frames](captures/boxes.json)
  before drawing. The [model builder](placement.mts) takes the constraint
  inputs directly.
- Each lossless clip shows the horizontal compression control with the
  declaration removed, then AppKit and inherited GPUI at 600, then AppKit
  and inherited GPUI at 400. [390×844 1×](390x844-1x.mp4),
  [390×844 2×](390x844-2x.mp4), [1440×920 1×](1440x920-1x.mp4),
  [1440×920 2×](1440x920-2x.mp4). Each decoded frame must match its PNG.

## Exclusions

The [SwiftUI leading diagnostic](leading.tsv) draws 11 text styles with
standard, tight, loose and omitted leading. All 176 direct comparisons
differ by 547 to 5,372 pixels and report a missing metric face. Standard
always matches omission in SwiftUI. Tight changes all 44 SDK pictures.
Loose changes 36, with no effect in subheadline or footnote. No keyword
or relative unit is inferred from these results.

The [detached Catalyst margin observations](../apple-arrows/captures/observations.json)
have no presentation container and no known arrow direction for any
of the four margins at 40 pt, 60 pt or omission. An AppKit anchor does
not establish popover placement. Those cases remain open.

## Replay

From the repository root on macOS with Metal, the macOS 26 SDK, Node,
FFmpeg and a matching offscreen draw-models binary, run

```sh
npm run build:native-map
bash .github/pr-evidence/apple-inheritance/replay.sh PATH_TO_DRAW_MODELS
```

The replay checks the archived scores, recaptures the full suite,
compares both tables and the capture directory, and decodes all four
clips. It leaves the host ledger and support matrix untouched.
