# Advances on either side of a balanced ellipsis

**Diagnostic only.** The trial corrected all four original advances, but
several captures got worse. The branch restores the original implementation.
The trial and its focused regression test remain at `45b437913`. The
pictures labeled after show that trial. No coverage credit was taken.

The two width errors came from rounding after the cut. The same source
text appeared on both sides of a generated marker with no source node.
Each change of node made the inline layout widen the previous piece to
the next 1/64 px. The final piece stayed at its measured advance.
This happened after the two candidates had already fit their budgets.

| Width in points | Extra prefix width | Extra marker width | Extra suffix width | Total error at 1× and 2× |
| --- | ---: | ---: | ---: | ---: |
| 390 | 0.0078125 | 0.0126953125 | 0 | 0.0205078125 |
| 1440 | 0.0009765625 | 0.0126953125 | 0 | 0.013671875 |

In the trial the generated balanced marker ends one measured piece and starts
another without widening either boundary. It keeps its own measured
width. A literal ellipsis, a real change of source within a piece and a
marker that pushes the suffix to the far edge retain their existing
rules. The change affects layout. It leaves glyph shaping, rasterization,
candidate selection, host facts and the support ledgers alone.

## Independent observations

The [SDK probe](runs.swift) obtains the full and truncated Core Text
runs and separately renders CATextLayer. It records UTF-16 source ranges,
glyph IDs, faces, positions and advances. The marker carries an attribute
so that a literal ellipsis in the source stays identifiable. The checker
matches retained glyphs to the original by source index, including
repeated text. It checks grapheme boundaries and whether the same face and
advance survived each cut. GPUI's report supplies text fragments, origins,
widths and boxes. Neither its picture nor any SDK picture supplies model
facts. Coordinates and totals use strict equality.

The [individual comparisons](checks.tsv) include every visible string,
advance, fragment origin and the independent image comparisons. The
[rounding trace](rounding.tsv) shows the two removed increments and the
change in the suffix origin. The unchanged picture checks use the original
full windows. The two pixel columns count differences above two channel
levels at the same pixel and outside the neighborhood at 24.

## Results on macOS SDK 26.5

All 40 visible strings agreed with Core Text before and after. With the
original filename, both widths kept the same source ranges as Core Text.
At 390 pt those were [0, 8) and [72, 80). At 1440 pt they were [0, 37)
and [43, 80). The trial reproduced the exact prefix, marker and suffix
origins and advances at 1× and 2×, with totals of 306.0498046875 and
1350.2197265625 pt. [Original and retained runs](runs.json) include
the source indices for each glyph.

Exact fragment geometry and total advance matches increased from 20/40
to 32/40. The other eight are the short and truncated fallback samples.
The SDK fallback face AppleSDGothicNeo-Regular has two 25.95 pt advances.
The nearest single-precision value is 25.950000762939453. Summing those
two advances explains the remaining difference of about 0.000001526 pt
even on the short control. Converting each SDK advance to single precision
for diagnosis reproduces all 40 trial totals exactly. The strict comparison
still uses the original SDK values and records all eight failures.

| Case, both widths and scales | Same-pixel differences before → trial | Neighborhood differences before → trial |
| --- | ---: | ---: |
| Middle | 41,472 → 41,448 | 13,384 → 13,386 |
| Repeated | 38,465 → 38,475 | 12,450 → 12,466 |
| Fallback | 43,510 → 43,535 | 13,921 → 13,944 |
| Combining | 50,350 → 50,394 | 14,273 → 14,287 |
| All 40 captures including controls | 246,444 → 246,499 | 76,954 → 77,009 |

All 24 uncut or end-truncated controls were byte-identical, including
literal ellipses. Five of the 16 balanced cases were also identical.
Nine balanced captures worsened by at least one measure. In particular,
at 1440 pt and 2× the neighborhood count increased by 5 for the filename,
19 for repeated text, 21 for fallback and 15 for combining clusters.
The corrected origins change raster placement. Altering placement to
compensate would change the experiment. No such adjustment was made.

The clips show each group in table order, with the base, SDK and trial
for 0.75 seconds each. See [mobile 1×](390x844/1x/compare.mp4),
[mobile 2×](390x844/2x/compare.mp4), [desktop 1×](1440x920/1x/compare.mp4)
and [desktop 2×](1440x920/2x/compare.mp4). Original PNGs are beside them.

The row issue is separate. A platform-supplied effective line ascent and
descent can set the existing metric overrides. A raw font ascent or an
integer frame origin does not establish a layer's fractional baseline.
Exact horizontal placement still snaps the row. The free placement
setting uses quarter pixels along both axes. A supplied line metric
alone therefore cannot guarantee the required independent row position.
The trial left all baselines unchanged.

The trial passed 147 focused layout tests, formatting, Clippy for all
layout targets with warnings denied, a wasm layout check and both native
GPUI builds. The replay writes both tables and exits nonzero to preserve
the capture regressions and strict fallback differences.

## Replay

Use the locked GPUI draw-models executable built on
`fd16c422e7807aa91ce5ca998cf7280a860f281d` as BEFORE and on
`45b437913e470e64afe176fc06d05e7123d03545` as AFTER. The four expanded
inputs come from the existing macOS truncation fixture. From the repository
root on macOS run

```sh
E=.github/pr-evidence/middle-advances
O=$(mktemp -d)
mkdir "$O/sdk" "$O/models" "$O/before" "$O/after"
xcrun --sdk macosx swiftc "$E/runs.swift" -o "$O/runs"
"$O/runs" "$O/sdk"
node "$E/models.mjs" "$E/expanded" "$O"
DUI_DRAW_BOXES=1 "$BEFORE" "$O/before.tsv"
DUI_DRAW_BOXES=1 "$AFTER" "$O/after.tsv"
node "$E/check.mjs" "$O"
```
