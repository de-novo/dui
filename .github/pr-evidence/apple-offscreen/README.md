# Windowless Apple controls

The host uses AppKit and Mac Catalyst on the M5. It captures only its
own offscreen graphics contexts. The renderer is the read-only
`draw-models` from 019de562662aa70eaf60fa24d2cfda2eb8201ce7
(SHA-256 `4141c981902533028b930ebada4d38e9bd8c5a07a007b3d62682d145cd395491`).
Its only renderer source change since 7966a46f4 was caret painting.
The converter comes from 7966a46f4. No iOS device results or coverage
credits are implied. The shared verdicts are unchanged.

## Controls

At 390×844 and 1440×920, each at 1× and 2×, three captures of each
SDK input must be byte identical. All 96 shared text images also agree
between AppKit and Catalyst. Every GPUI comparison checks the entire
physical RGBA buffer. Zero differences means exact equality.

| Family | Exact images | Remaining differences |
| --- | ---: | --- |
| Paragraph spacing before, 10, 20 and omitted | 48/72 | Each blue case differs by 1,320 pixels at 1× and 2,634 at 2×. Black and implicit ink agree. |
| Fixed advance, 15, 24, 30 and omitted | 48/96 | All blue cases and both neutral 15-point cases differ. Black and implicit ink agree at 24, 30 and omitted. |
| Leading | 12/28 | Tight and loose differ on both hosts. The custom font keeps its normal spacing. Omitted and SwiftUI standard agree. |
| Detached arrow | 0/36 | Even at matching dimensions the two painters disagree on diagonal edges. With width or height omitted the application supplies zero and the model uses 24 or 12. |

[Text results](results.tsv) give host, viewport and scale, case, physical
line comparison, SDK and GPUI differences from omission, then SDK versus
GPUI differing pixels. [Positions](positions.tsv) pair every TextKit
glyph's physical x, baseline, line top, used width and height with the
GPUI report for each line. Only line origins and extents are compared.
SwiftUI emits no TextKit positions here. The named face must supply each
TextKit glyph. The GPUI family and all ten local and root units are
checked at 23 and 18 points. [Descriptor measurements](leading.txt)
show family class, variant, resolved name, size, leading, line height,
first fragment height, next fragment top and requested trait retention.
Only the preferred title and body styles retain the tight and loose
traits. The earlier [system title failures](../appkit-ticks/typography.tsv)
remain open. A partial underline range is not an independent SDK inset.

[Ink](ink.tsv) shows the overlap pixel count and mismatches inside and
outside it. Glyphs are located from TextKit origins and the separated
30-point reference. The measured ink union must exactly reproduce the
15-point ink footprint. For black and implicit ink all 47 mismatches at
1× and 46 at 2× are in overlaps. Blue also differs at 655 and 1,398
pixels outside overlaps. Changing the glyph spacing alone cannot fix
the blue omission. In GPUI, brighter ink goes through the browser tone
curve in `glyph_ink.rs`. This observation does not establish a replacement
blending rule.

The common frame, color and font facts go through the AppKit converter.
Catalyst supplies the UIKit spacing, advance and trait declarations.
The AppKit spacing and advance and SwiftUI custom leading values are
direct model diagnostics. [Metric replays](metrics.tsv) give viewport,
case, measured basis, requested multiple, full report equality, RGBA
equality and SDK mismatch count. All 160 match SDK pixels. Only 144
also restore geometry exactly. For 30-point advances, cap, ic, rex and
rcap produce fractional width discrepancies at all four views.

The [margin probes](margins.tsv) vary one side at a time against the
same source. All four views give the same rows of requested side and
variant, SDK value, container present and direction known. Neither
placement observation is available without presentation. The [arrow
probe](arrows.tsv) instead calls the application's actual background
view with a fixed body and an explicit top edge. Rows give viewport,
case, differing pixels and reference and renderer RGBA hashes. Only
the arrow changes. This does not establish popover placement.

## Replay

Build the native map Wasm with `npm run build:native-map` and use the
pinned renderer. From the repository root run the following with a fresh
scratch directory. The script compiles local, ad hoc signed Catalyst
executables, compares all captures and checks every recorded row,
including the failures.

```sh
bash .github/pr-evidence/apple-offscreen/replay.sh DRAW_MODELS SCRATCH
```
