# Safe areas and detached overlays on macOS

These are opt-in model comparisons with SwiftUI and AppKit. The SDK draws
offscreen on macOS 26.5 with Xcode 26.6. Neither host presents a window.
This evidence does not change support, extraction, layout or painting.
The [baseline](baseline.mts) checks both verdict files at
`437c5503b31851c401b915590fb0ea807eb870e5` and counts 43 hosts,
2,487 observations and 246 series.

## What the hosts measure

[SwiftUI](Safe.swift) sets a real safe area with 28 pt above, 32 pt below,
16 pt leading and 24 pt trailing. The fill ignores selected edges with
`ignoresSafeArea`. ImageRenderer draws each result over white. The model
receives an ordinary inset rectangle, the corresponding physical viewport
insets and the writing direction. Only the comparison reads the SDK pixels
to find the resulting rectangle. With no keyboard, ignoring the container
and ignoring all regions are indistinguishable. Both extend to the viewport
and differ from the omitted and top-only controls. Ignoring the keyboard
alone changes nothing.

[AppKit](Overlay.swift) uses a fixed viewport and a 24 pt anchor. Auto
Layout positions a 96×64 pt panel against logical edges, over the anchor
or below it. For the four margin experiments the anchor touches one edge.
A required physical clearance of 40 or 60 pt takes precedence over the
preferred centering constraint. The omitted clearance is zero. The SDK
solves all frames before Core Animation paints the solid layers. The
checker verifies every frame by ID. These are custom overlays. The two
auto controls use the same reference as omission and earn no credit.

[Models](scenes.mts) use explicit values. GPUI also draws each margin
using the measured ch, ex, cap, ic and lh units at the target (23 pt)
and document (18 pt). The SDK inputs stay in points. Removing the changed
declaration must yield the exact omitted model. Every restored draw must
match the direct boxes, font reports and RGBA bytes. The safe-area token
and inheritance trials use top and bottom. Removing child inheritance
leaves the parent's declaration in place and must restore the omitted
picture.

## Results

Each scene runs at 390×844 and 1440×920 points, at 1× and 2×, in both
writing directions. Three SDK passes for each of the 224 inputs yielded
identical captures. [Direct results](sources.tsv) show 216 exact matches
and eight mismatches. Equality requires full RGBA bytes, matching frames
and empty GPUI diagnostics. The separate [effect check](effects.tsv)
requires more than eight marks against both omission and an alternate
using the shared neighborhood comparison at threshold 24. It never
relaxes equality.

| Group | Exact direct images | Visible trials | Minimum marks vs omission | Minimum marks vs alternate |
| --- | ---: | ---: | ---: | ---: |
| Safe area | 72/80 | 80 including 32 derived forms | 9,798 | 20,996 |
| Anchor placement | 48/48 | 32 | 12,284 | 10,840 |
| Physical clearances | 96/96 | 64 | 5,114 | 2,556 |

All [640 derived margins](metrics.tsv) matched. Four edges, ten units,
two amounts and eight views account for every row. Of the 57 distinct
forms with a visible trial, five already have GPUI support and two match
in LTR only. The other **50 candidates** span all eight views. They are
safe-area top, bottom, horizontal pair, all, container, token and inherit,
anchor start, end and over, and the 40 metric margins. None is registered
here.

### Failures and limits

* In RTL each GPUI safe-area start draw matches the SDK end draw and vice
  versa. At 390×844 the SDK start panel begins at x=24 and is 366 pt wide.
  GPUI starts at x=0 with width 374. The reversed strip differs by 31,360
  pixels at 1× and 125,440 at 2×. Desktop gaps are 34,400 and 137,600.
  The [edge resolver](../../../crates/dui-layout/src/engine/safe_area.rs)
  reads Direction while the models supply WritingDirection. Both keywords
  remain open.
* [Tick transitions](ticks.tsv) compare the prior [NSLevelIndicator
  captures](../appkit-ticks/README.md) with their pinned RGBA hashes.
  Changing three major divisions to two or omitting the count changes
  exactly the same pixels and colors in all eight comparisons. Switching
  sides also moves the bar and disagrees in all four views. Every full
  image still differs at the bar. No tick receives credit.
* The [detached UIKit host](../apple-arrows/README.md) lacks a presentation
  container. The [leading trials](../apple-inheritance/README.md) lack
  the metric face. [Material spacing](../apple-proof/README.md) gave no
  visible effect. No system popup, device inset, active keyboard, or iOS
  rendering is verified by this experiment.

### Captures

Each clip shows omission followed by SDK and GPUI pairs for top and
bottom, start and end placement, and the two left clearances in ch.
The LTR sequence precedes RTL. The final four frames show the two RTL
safe-area failures. Every decoded frame must equal its source.

[Phone 1×](390x844-1x.mp4) · [Phone 2×](390x844-2x.mp4) ·
[Desktop 1×](1440x920-1x.mp4) · [Desktop 2×](1440x920-2x.mp4)

## Reproduction

Run from the repository root with the pinned parent available, the
repository Node dependencies, the macOS SDK, Metal and ffmpeg.

```sh
npm run build:native-map
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --bin draw-models
bash .github/pr-evidence/apple-safe/replay.sh adapters/render-gpui/tools/draw-models/target/debug/draw-models
```

Pass the built executable's actual path when using a custom Cargo target.
The [replay](replay.sh) compares all regenerated tables and captures and
verifies every decoded clip frame. Run the [archive tests](proof.test.mts)
alone with `node --test .github/pr-evidence/apple-safe/proof.test.mts`.
