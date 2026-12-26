# Fixed advances in ordinary and grouped text

The [offscreen AppKit host](Glyphs.swift) draws six TextKit 1 strings on
macOS 26.5. Each uses a 23 pt face. The host sets the font descriptor’s
fixed advance to 32 pt, 40 pt or leaves it unset. It records glyph IDs,
origins and used widths before drawing. The [model](scenes.mts) sets
`fixedGlyphAdvance` directly. It receives the same authored fonts,
strings, frames and tab stops, without any measured positions.

The ordinary draw, a full-size `bounded-group` and a group clipped at
105 pt exercise GPUI with identical text. The SDK reference for clipping
uses a rectangle in the graphics context. The [checker](check.mts)
compares each clipped frame to a crop of its own unclipped frame, down to
the RGBA bytes. It checks the omitted trees by removing the declaration.
The ordinary pictures and all pictures without a fixed advance must stay
byte-identical to the baseline.

## What moved

With a 32 pt advance the Hebrew glyphs start at 96, 64, 32 and 0 pt in
source order. The four Hoefler Text fi ligatures occupy 128 pt. The
Japanese text with a zero-width break also occupies 128 pt. GPUI used
to measure those rows at 256 and 160 pt. The middle column starts at
61 pt and the last glyph ends at 238 pt for either advance. In the
combining row the x after q and its acute accent starts at 32 pt.

[Scores](scores.tsv) cover two viewports (390×844 and 1440×920), each
at 1× and 2×. Of the 216 rows, 96 have a fixed advance and use a group
with or without clipping. Across these 96 rows:

- The number of widths equal to TextKit’s rose from 64 to 96.
- All horizontal ink spans now agree with ordinary GPUI drawing under
  the same clip. They agree with TextKit in 80 rows. The accent on q
  stays at its shaped offset in GPUI while TextKit moves it.
- Against ordinary GPUI, the count of pixels that had ink on only one
  side fell from 134,004 to 128. The masks match in 88 rows. The eight
  combining rows at 2× differ by 16 pixels each. The omitted comparison
  has the same 16-pixel difference at 2×.
- Raw RGBA differences against TextKit fell from 188,512 to 96,852
  pixels. All 96 rows improved and none matched byte for byte. Edge
  shades still differ. The ordinary Hebrew and ligature rows also
  differ from AppKit vertically.

Widths and TextKit origins are in points. Ink spans are inclusive
nonwhite device columns relative to the label. The mask counts compare
nonwhite pixels at their actual x and y positions. The final three
columns count any RGBA difference per pixel over a full-width row.
[Frame hashes](frames.tsv) cover the entire window.

## Replay

Run `bash .github/pr-evidence/apple-glyphs/replay.sh BEFORE AFTER`
from the root with the native-map tools WebAssembly available and the
two macOS draw-models executables. BEFORE uses the renderer at
`eca1a58fcd624cb11c68cbe7fec981af90f401ca`. AFTER uses this change.
The host draws twice. Replay compares both tables, the saved 32 pt
pictures and all decoded frames in the four clips. Each clip shows
TextKit, ordinary GPUI, grouped GPUI before and after, clipped TextKit,
then clipped GPUI before and after.

These controls exercise the renderer. They give no additional credit
for extraction, iOS, marked control characters or a different shaping
backend. The shared evidence counts are unchanged.
