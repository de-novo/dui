# Middle truncation on macOS

**The retained characters now agree. The full comparison still fails.**
At 30 pt, the 326 pt line keeps eight characters on each side of the
ellipsis. The 1,376 pt line keeps 37 on each side. Previously the prefix
had one extra character in each line. The 15- and 63-character controls
are unchanged. Two of eight middle comparisons and two of eight effective
end resets pass. Neither value earns a new support claim.

[Before](../text-effects/appkit-values-truncation.tsv) and [after](after.tsv)
use the same [CATextLayer host](../../../scripts/platforms/text-effects/truncation.swift),
macOS SDK 26.5 and unmodified platform comparator. The baseline is the
archived run at `0e11a75ab`. The new run at `e0e94e62d` rebuilt the mapper,
control expander and GPUI drawer. All 24 SDK captures match the baseline
byte for byte. The only changed GPUI pictures are the four full-width
middle cases. The expanded models differ only in the keyword for middle.

| Window | Scale | Full-width middle before | After | Other frame after | End reset after, full width |
|---|---|---:|---:|---:|---:|
| 390 × 844 | 1× | 1,121 different | 7 equal | 7 equal | 4 equal |
| 390 × 844 | 2× | 6,364 different | 2,477 near | 2,250 near | 2,418 near |
| 1440 × 920 | 1× | 3,783 different | 25 near | 19 near | 23 near |
| 1440 × 920 | 2× | 23,686 near | 10,875 near | 9,085 near | 11,025 near |

Numbers are marked pixels in each full window. The separate RGB count
includes antialiasing at the original coordinates. A vertical offset and
different glyph edge coverage remain visible. No alignment, cropping,
font change or tolerance adjustment contributes to these scores.

## Full windows

Each clip shows GPUI before, the SDK, GPUI after and the omission control,
first for the available width and then for the odd character budget.
Each frame lasts 0.875 seconds. The adjacent PNGs are the source images.
The [audit](../../../adapters/render-gpui/scripts/check-text-effects.mjs)
verifies that removing only the balanced setting restores the separate
end picture exactly. Removing an explicit end reset restores middle.
Removing standalone end changes nothing.

| Window | Scale | PNGs | Clip |
|---|---|---|---|
| 390 × 844 | 1× | [Before](390x844/1x/before.png) · [SDK](390x844/1x/sdk.png) · [After](390x844/1x/after.png) · [Omitted](390x844/1x/omitted.png) | [Compare](390x844/1x/compare.mp4) |
| 390 × 844 | 2× | [Before](390x844/2x/before.png) · [SDK](390x844/2x/sdk.png) · [After](390x844/2x/after.png) · [Omitted](390x844/2x/omitted.png) | [Compare](390x844/2x/compare.mp4) |
| 1440 × 920 | 1× | [Before](1440x920/1x/before.png) · [SDK](1440x920/1x/sdk.png) · [After](1440x920/1x/after.png) · [Omitted](1440x920/1x/omitted.png) | [Compare](1440x920/1x/compare.mp4) |
| 1440 × 920 | 2× | [Before](1440x920/2x/before.png) · [SDK](1440x920/2x/sdk.png) · [After](1440x920/2x/after.png) · [Omitted](1440x920/2x/omitted.png) | [Compare](1440x920/2x/compare.mp4) |

## Reproduction

Use the [text host replay](../text-effects/README.md#replay). Compare
`$O/appkit-values-truncation.tsv` with [after.tsv](after.tsv). The audit
returns 2 for the remaining unequal pictures. Check the archived series
without any SDK using `node --test adapters/render-gpui/scripts/text-evidence.test.mjs`.

The independent [proportional type probe](proportional.swift) compares
the original layer at 2× with two explicit shortened strings painted
without truncation. It uses Helvetica, four strings including decomposed
accents, and seven widths. The [output](proportional.txt) gives the input,
width, Core Text UTF-16 ranges, independent and tail-first candidates,
then their two exact bitmap comparisons. Independent half widths match
28 of 28 times. Tail-first matches 18 of 28. These are native measurements
of the fitting rule and do not confer renderer credit.

```sh
xcrun --sdk macosx swift .github/pr-evidence/balanced-middle/proportional.swift
```
