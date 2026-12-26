# Directly set signed offsets on a detached custom UIKit Background

On Mac Catalyst the [host](Arrows.swift) directly sets a signed
`UIPopoverBackgroundView.arrowOffset` on the application's
[custom Background](../../../scripts/platforms/value-host/Popovers.swift).
The application draws the triangle with `UIBezierPath` in `Background.draw`.
UIKit supplies the API and rasterization. The harness supplies the edge
and offset.
It draws the view into a UIKit image context without a window, presentation,
or simulator. The 132×72 pt body starts at (40, 64). The view extends
outward by the arrow height on the requested edge. The [input builder](inputs.mts)
gets the body and declarations independently of the measured SDK frame.

## Offset

For a white 24×12 pt arrow on black, the signed amounts +14 and −18 pt
and the omitted value agree on all four edges at 390×844 and 1440×920,
each at 1× and 2×. All 48 [full images](direct.tsv) agree byte for byte.
The smallest [effects](effects.tsv) are 254 marks on omission and 304
on changing the amount. Both exceed the required eight.

The [offset findings](findings.json) contain one direct dp result and
34 equivalent forms, including ten local and root font units. Each of
the 35 forms must pass both amounts on all four edges in all four views.
All 1,120 [comparisons](forms.tsv) restore the pixels, boxes and reports.
The checker removes the declaration and redraws the omitted control. It
also rejects a missing font, a missing metric glyph and an incorrect root
metric. The registered Droid Sans Fallback face is 18 pt at the root and
23 pt locally. The view has no text. These explicit font contexts exercise
length conversion independently of the drawing. The model uses a light
color scheme with explicit ink and ground colors.

The [source model](../../../docs/en/source-model.md) defines the signed
distance from an edge midpoint. The [picture gate](../../../docs/en/render-gpui.md)
requires the declared value, an equal host picture and a visible change on
removal. These observations cover that model value on this custom background
only. They establish no system placement, stock popover, iPhone, AppKit or
source extraction result.

## Failures retained

Of 120 direct controls, 64 match and 56 differ. At the same +14 pt offset, crossing geometry with ink and ground isolates
two differences. The following counts are differing RGBA pixels at 1× / 2×.
Both viewport sizes give the same counts.

| Base × height in pt | White on black | Blue on white |
| --- | ---: | ---: |
| 24 × 12 | 0 / 0 | 24 / 48 |
| 30 × 18 | 60 / 120 | 60 / 120 |

Every mismatch for the 30×18 pt offset controls touches a diagonal of
the triangle. The maximum channel difference is 17. Changing the colors
alone leaves the same count. At 24×12 pt the blue control differs by one
channel level. The checker applies no tolerance or color correction.

The original 36 blue width, height and offset comparisons still fail.
The 20 pt width at 1× gives just eight GPUI omission marks. The separate
gray controls agree at both explicit widths (12 and 48 pt) and heights
(6 and 24 pt). Omission leaves zero in the fixture class while the model
uses 24 and 12. An omitted edge leaves the fixture pointing up, whereas
the unanchored model draws no automatic arrow. Each of these three
omissions differs by 156 / 600 pixels. No size or edge form is credited.

The [observations](captures/observations.json) record each side's
40 pt, 60 pt and omitted margin. None supplies a presentation container
or a known direction. Measuring placement requires an actual presentation.

## Replay

From the repository root, build the native-map WebAssembly tool and use
a matching GPUI draw-models binary. The default command compiles the
offscreen SDK control, checks three byte-identical runs per view and
compares all outputs against this directory. Append `--recorded` to use
the committed SDK images instead.

```sh
npm run build:native-map
bash .github/pr-evidence/apple-arrows/replay.sh PATH_TO_DRAW_MODELS
```

The [frame index](frames.tsv) verifies each original RGBA buffer in
[390×844 1×](390x844-1x.mp4), [390×844 2×](390x844-2x.mp4),
[1440×920 1×](1440x920-1x.mp4) and [1440×920 2×](1440x920-2x.mp4).
Each clip shows GPUI with the offset omitted, then native +14, GPUI
+14 in ic, native −18 and GPUI −18 in ric. Only the input changes.


The full registration check runs the live group. It pins the input program,
application drawing, reports and captures before it accepts a ledger entry.
Pass `--record` to the check to add this host after the live comparison.

```sh
DUI_DRAW_MODELS=PATH_TO_DRAW_MODELS cargo run --locked -p dui-check -- custom-arrows
```
