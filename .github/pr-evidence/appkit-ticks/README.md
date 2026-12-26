# Windowless Apple controls

These opt-in comparisons use the macOS 26 SDK on the M5. Each group runs at
390×844 and 1440×920 points at 1× and 2×. Only the nested replicator adds
a support finding. No simulator or UIKit host runs here.

## Level indicator

The host asks a continuous capacity NSLevelIndicator for its intrinsic
height and tick rectangles and draws the control. The model receives the
input frame, value, range and requested divisions. The measured look
supplies the row height, color and mark lengths. The major divisions must
land on actual ticks. For example, four major divisions among eleven
ticks leave just the two ends large.

The 48 comparisons in [scores.tsv](scores.tsv) include both sides, default
placement, one tick, fractional spacing, omitted and changed major counts,
a token and explicit inheritance. Every SDK tick rectangle matches pixel
for pixel and the bar discrepancies shrink in every comparison. The total count of differing pixels falls from 1,096,260 to 240,756.
The edges of the capacity bar still differ. Discrete gauges and marks on both sides
keep their diagnostics. These observations do not establish a slider rule.

## Positioning

The [guide controls](insets.swift) put an NSControl beside a layout guide
whose dimension is half its parent's size plus 4 or 28 points. The omitted
control has no such relationship and starts against the near edge. Each
side varies independently. All 48 [frames and RGBA images](axes.tsv)
match exactly. The changed and omitted controls both move visible pixels.

Only a live layout can report which absolute or fixed insets it solved.
The sparse result stores the original typed expression by node and side.
The solver rechecks the percentage basis. The report requires finite box
geometry and the same viewport and declaration. Neither the stored box
tree nor serialized layout facts supply that evidence after a round trip.

## Repeated copies

[reference.swift](reference.swift) builds a parent and child CAReplicatorLayer
with the same mixed tint. Removing the child's tint gives the single-tint
picture. The alternate changes only the child's tint. A separate single
layer with the same mixed tint is an incorrect reference for inheritance.
The verifier requires exactly the four views and checks the SDK source and
RGBA digests, all boxes, every pixel of every copied tile and the unchanged
surroundings. All 20 replay draws match. The broader set of 48 comparisons
in scores.tsv also covers identity, transparency and direct colors.

## Additional Apple lengths and keywords

The starting GPUI column at 077a58920 has 143 open candidates across these
families after excluding the eleven unresolved placeholders.

| Family | Open | Observation |
| --- | ---: | --- |
| Four placement margins | 40 | Each saved iPhone case moves its source as well as changing the margin. |
| Arrow width and height | 22 | The small-arrow case changes both dimensions together. |
| Arrow offset | 35 | UIKit supplies the offset. The saved host never sets it independently. |
| Fixed glyph advance | 11 | The macOS font descriptor changes visible text, but even the omitted control differs from GPUI. |
| Paragraph spacing before | 10 | The changed gap moves both later paragraphs. The baseline glyph pixels differ. |
| Font leading | 14 | SwiftUI title resolves standard and omitted to the same gap. Tight and loose change pixels. The face lacks a complete verified metric set and the SDK pixels differ. |
| Concentric minimum | 11 | The [existing SwiftUI measurements](../apple-metrics/after.tsv) show matching bounds but 52 and 100 different pixels at the original minimum at 1× and 2×. |

The saved phone size records alone cannot prove alternate and omitted
controls at all four views. The [text probes](typography.tsv) use a real
NSFontDescriptor and NSMutableParagraphStyle, plus SwiftUI ImageRenderer.
For the two TextKit properties the model declarations are direct diagnostic
inputs. They make no claim about the macOS reader. The initial SwiftUI cgImage conversion varied the low bits of 31 pixels
between two omitted 390×844 captures at 1×. ImageRenderer now draws into
the destination sRGB context directly. Replay requires three byte-identical
captures of each text control at every size and scale.

The host verifies glyph
coverage with the registered Droid Sans Fallback face. Local and root
metrics come from the actual 23 and 18 point GPUI fonts. The [unit diagnostics](metrics.tsv) re-express each of the two amounts in
ten local and root units, restoring the same text leaf before every draw.
All 160 GPUI images agree with their own dp baseline. Only 132 reports
also match exactly. In 28 fixed-advance cases floating-point widths differ
(for example, 75.00000000000001 versus 75). None of the 160 images match
the SDK. No reset or additional equivalent length is credited.

## Replay

Build the native map Wasm and draw-models in this checkout. Keep a copy
of the expand_controls example built at 077a58920 and build it again
here. From the repository root run the following with the three binary
paths. The script compares fresh SDK and renderer output with the pinned
scores and verifies the four lossless clips. Each clip shows the old
gauge, current placements and major counts, the SDK reference, and the
nested, removed and alternate tints.

```sh
bash .github/pr-evidence/appkit-ticks/replay.sh OLD_EXPAND NEW_EXPAND DRAW_MODELS
node --test .github/pr-evidence/appkit-ticks/audit.test.mts adapters/render-gpui/scripts/replicators.test.mts
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host appkit-replicators --tool DRAW_MODELS
```

The last command draws fresh GPUI pictures using the archived SDK controls.
Only a complete unfiltered run can write the scoped finding with `--proofs`.
