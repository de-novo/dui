# Offscreen Apple model comparisons

Run on macOS 26.5 with Xcode 26.6 (17F113). The hosts draw into memory.
They do not launch an application window, browser, simulator or emulator.
Only the model uses inheritance and metric units. The references receive
explicit SDK inputs. The results establish model behavior for these scenes.
They make no claim about extracting a declaration from an application,
stock iOS controls, automatic placement or an actual device.

## Results

Every control runs at 390×844 and 1440×920 points at both 1× and 2×. We
repeat each SDK capture three times. A positive requires equal dimensions,
identical full RGBA bytes, no open or unresolved rendering issues, and
more than eight visible marks for **both** removal and the alternate.
The mark test uses the shared neighborhood comparison with threshold 24
only to establish a visible effect. No tolerance applies to equality.

| Reference | Positive comparisons | Minimum removal marks | Minimum alternate marks |
| --- | ---: | ---: | ---: |
| [Earlier AppKit alignment and placement](../apple-inheritance/scores.tsv) | 168 | 218 | 218 |
| [AppKit sibling constraints, stacking and coordinates](forms.tsv) | 48 | 380 | 764 |
| [SwiftUI clipped tiles](forms.tsv) | 88 | 144 | 144 |
| [Core Graphics isolated layers](blends.tsv) | 48 | 1,406 | 1,404 |

The 352 positive comparisons give 35 host findings. Each has a four-view
series. Five inherited values and ten concentric minimum lengths gain a
GPUI example. Three previous Chrome examples (left, top and zIndex
inheritance) also have a native comparison. Both checks remain required.
Existing host findings remain in the ledger. The twelve layer results do
not change the failed Web comparisons or their GPUI status.

### Detached AppKit controls

The single host `mac-appkit-detached-controls` covers all four optical
insets in LTR and RTL with both constraint systems, both axes of content
hugging and compression resistance, absolute and sibling rules, left and
top coordinates and layer order. The [original references](../apple-inheritance/README.md)
and [new controls](Controls.swift) use AppKit views and a common
CARenderer. Only the host measures the solved [frames](captures/boxes.json).
The checker verifies each element by ID, including transparent content.

The new [model](controls.mts) keeps the anchor's own constraints when it
moves the target's declaration to the parent. Its removal control deletes
only the child's inheritance. Sibling gaps are 8 and 32 pt. The rules
place edges, align centers or set both dimensions relative to the sibling.
The resizing target starts at parent width with 80×24 pt transparent
content. Its fixed-size counterpart stays 80×24 in GPUI and fails.
The two frame controls change one coordinate at a time. The painted layer
moves from the default depth to 2 or 4 against peers at 1 and 3.

### SwiftUI tile visibility

[Surfaces.swift](Surfaces.swift) uses ImageRenderer and a 240×200 pt
panel inside a container with a 24 pt corner and 20 pt padding. The panel
has three 6×6 pt tiles at each corner. A rectangular clip shows all twelve.
A 40 pt concentric minimum shows eight and 88 pt shows four. No sampled
edge or measured position goes into [the model](panels.mts). The test
restores each explicit amount via inheritance and via ch, ex, cap, ic, lh
and their root counterparts. The two measured Droid Sans Fallback sizes
are 23 pt local and 18 pt root. It checks the font reports and boxes on
both application and removal.

This is a visibility comparison. [Solid fills and zero minima](diagnostics.tsv)
still differ at the edge. At 1× the two solid fills differ by 460 and 948
pixels, and at 2× by 1,064 and 2,318 pixels. They earn no proof. Changing
GlassEffectContainer spacing between 4 pt, 32 pt and omitted produced the
same pixels over the gradient in every view. No materialUnionDistance
form qualifies. We retain the earlier 64 physical-frame no-effects and
the 176 unverified leading cases without assigning credit.

### Completed layers

[Core Graphics](Layers.swift) composites a bitmap with overlapping
rectangles and transparent margins over two destination rectangles.
A later black bar crosses the result before the isolated group is placed
at 80% opacity over white. The [model](layers.mts) sets the operator on
the whole source. Explicit normal equals omission. Each of twelve other
operations must differ from omission and XOR (source for the XOR trial),
and all twelve produce distinct pictures. The SDK uses copy for source
and plusLighter for plus. No destination-only or modulate claim is made.

## Evidence and replay

Each clip shows sibling sizing, layer order, clipped tiles and compositing
in that order. Each group starts with omission, then two SDK/model pairs.
The [clip checker](clips.sh) decodes every frame and compares its bytes.
[390×844 1×](390x844-1x.mp4) · [390×844 2×](390x844-2x.mp4) ·
[1440×920 1×](1440x920-1x.mp4) · [1440×920 2×](1440x920-2x.mp4).

Use the repository toolchain with the native-map WebAssembly target,
Node dependencies and ffmpeg installed. From the repository root run

```sh
npm run build:native-map
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --bin draw-models
cargo run --locked -p dui-check -- apple-controls
```

Set `DUI_DRAW_MODELS` to the executable for a nondefault Cargo target.
The [replay](replay.sh) recreates the SDK images, frame records and scores
in temporary directories and compares the archives. The normal column
check verifies the pinned evidence on any OS. The separate
`apple-controls --record` command registers those reviewed results after
checking the historical platform and picture ledgers at
`6b86e4edc378d6654d97176974695d4b051c2ca0`. That command needs the
parent commit locally. It permits later groups and rejects a partial or
modified existing registration.
