# Edge smoothing and glyph accumulation

The proposed single coverage mask for a run fails the native controls.
Changing how edges are smoothed and grouping translucent drawing are
independent operations. This experiment adds no model value, renderer
branch, reader rule or support claim.

## Reference

The installed macOS SDK's CoreGraphics.framework header `CGContext.h`
documents `CGContextSetShouldSmoothFonts` as graphics state and
`CGContextSetAllowsFontSmoothing` as a context permission. Both must be
on, antialiasing must be enabled, and the destination must support the
operation. Neither setter alone describes a view's final ink.

[Ink.swift](Ink.swift) draws the same five registered glyphs at the
positions returned by TextKit, with both 30-point and 15-point advances.
The two surfaces are opaque white and an existing tan fill. The controls
use omitted ink, black, blue, blue with alpha 128/255 and five individually
colored glyphs including a translucent one. Every combination runs at
390×844 and 1440×920 at 1× and 2×, with smoothing on and off. Turning
off either flag separately must exactly reproduce turning both off.

[Transfer results](transfer.tsv) record width and scale, surface, ink,
advance, smoothing and six pixel counts, in order.

1. Attributed string versus Core Text drawing by color run.
2. Attributed string versus Core Text drawing one glyph per call.
3. Run versus per-glyph calls. The multicolor case has one glyph per run.
4. Difference from the same attributed string with smoothing enabled.
5. For blue only, differing red samples from black on the same ground.
   Both sources have zero red. A common scalar edge opacity would leave
   the same red channel. Other colors have a dash.
6. Difference when drawing the attributed string into a transparency
   layer over the same surface.

The first three counts are zero throughout all 160 rows. Each of the
80 smoothing changes is visible. For separated blue glyphs on white,
847 red samples differ from black at 1× and 1,638 at 2× with smoothing
enabled. With smoothing disabled both counts are zero. One mask
for all foreground colors cannot reproduce this behavior.

Grouping changes 128 of the 160 images, including all 80 overlapping
cases. For opaque black on white, grouping changes zero separated
pixels but 79 overlapping pixels at 1×. Even separated black changes
770 pixels at 1× on tan. This also rules out deducing a run's transfer
from its mask over a white background.

## Renderer comparison

[Scores](scores.tsv) give the control and current mode, line geometry,
and differing physical RGBA pixels against the smoothed and unsmoothed
SDK pictures. Geometry compares the resolved family, baseline, text
and advance sum. The default is omission. Each of the other modes is
explicit. The windowless map renderer rejects subpixel mode because its
application has one text rendering mode. The test checks that specific
diagnostic and never scores its fallback.

All 240 renderable rows agree on those line measurements. Eight match
the smoothed SDK image exactly, all with default smoothing, omitted or
black ink, separated glyphs and a white background. None match the
unsmoothed image. The other 80 rows are the rejected subpixel requests.

The Apple input rules carry neither the effective graphics state nor
the destination's ability to smooth this run. A text color, platform
name or matching sample cannot supply those facts. In particular,
neither a new smoothing keyword selected by platform nor the existing
grayscale mode establishes the native blend. A producer would first
need to capture the effective context settings and supported target
at draw time. Composition of distinct draws must remain separate.
The earlier [Apple controls](../apple-offscreen/README.md) and existing
web, Android and Flutter behavior stay intact.

## Replay

Use the same native map Wasm and verified read-only renderer as the
Apple controls. Run from the repository root with an empty directory.

```sh
bash .github/pr-evidence/apple-ink/replay.sh DRAW_MODELS SCRATCH
```
