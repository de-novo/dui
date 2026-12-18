# Cell-proof analysis for GPUI 0.3

Date: 2026-12-18. Machine-readable failure data: `cell-proof-comparison.json`.

## Result

The full generated proof run against the GPUI 0.3.0 binary completed all **377** generated cell proofs at concurrency 4: **349 passed, 28 failed**. A near-pristine pre-upgrade GPUI 0.2.2 control also completed all 377 proofs with **the same 349 passing cells and the same 28 failing cells**. In 27 of those 28 cells the stderr was byte-for-byte identical; only `style.color=color` differed in which fixed glyph samples were hit. A second GPUI 0.2.2 dependency-isolation baseline—the current adapter/layout source backported to the old GPUI API—produced the same result.

The pre-upgrade control is not bit-for-bit pristine. The exact parent source (`8b3eb221ea13763b95e59c7138bcc8cdc3c0b99f`) no longer compiled because the standalone adapter had already bitrotted after `dui-layout` added the required `TextStyle.overflow_wrap` field. The control received one compile-only repair setting `overflow_wrap` to `"normal"`, the same default `dui-layout` already uses when the property is absent. No GPUI API backport or renderer-semantics change was made. This bitrot is additional evidence that the adapter and its proof metadata were not being continuously validated before the upgrade.

Conclusion: **the GPUI 0.3 upgrade did not reduce the strict cell-proof pass count**. The important negative result is older: the render column still records 377/1382 cells as supported, but only 349 of those 377 currently pass their strict assertions in either the GPUI 0.2 controls or the GPUI 0.3 run. The support metadata is stale relative to the current renderer semantics. The column and docs were intentionally not regenerated in this slice because that is a maintainer/slice-2 decision, not a silent downgrade hidden inside an upgrade PR.

## Exact failing cells

- `style.rowGap=length:percent`
- `style.borderWidth=length:px`
- `style.borderWidth=length:rem`
- `style.borderWidth=length:em`
- `style.borderWidth=length:percent`
- `style.borderWidth=length:pt`
- `style.borderWidth=length:dp`
- `style.borderWidth=length:vw`
- `style.borderWidth=length:vh`
- `style.borderWidth=length:svw`
- `style.borderWidth=length:svh`
- `style.borderWidth=length:lvw`
- `style.borderWidth=length:lvh`
- `style.borderWidth=length:dvw`
- `style.borderWidth=length:dvh`
- `style.borderWidth=length:vmin`
- `style.borderWidth=length:sp`
- `style.borderWidth=clamp`
- `style.borderColor=color`
- `style.borderRadius=length:percent`
- `style.fontSize=length:px`
- `style.fontSize=length:rem`
- `style.fontSize=length:em`
- `style.fontSize=length:pt`
- `style.fontSize=length:dp`
- `style.fontSize=length:sp`
- `style.fontSize=clamp`
- `style.color=color`

Representative exact stderr at 390×844 (capture backing pixels; logical coordinates are doubled):

```text
style.rowGap=length:percent:
sample 3 at 44,412: expected #2563eb, got #ffffff, delta 218,156,20

style.borderWidth=length:px:
sample 1 at 40,360: expected #123456, got #2463eb, delta 18,47,149
sample 2 at 55,360: expected #123456, got #2463eb, delta 18,47,149
sample 5 at 624,360: expected #123456, got #2463eb, delta 18,47,149
sample 6 at 639,360: expected #123456, got #2463eb, delta 18,47,149
sample 7 at 640,360: expected #ffffff, got #2463eb, delta 219,156,20
sample 9 at 340,40: expected #123456, got #2463eb, delta 18,47,149
sample 10 at 340,55: expected #123456, got #2463eb, delta 18,47,149
sample 13 at 340,664: expected #123456, got #2463eb, delta 18,47,149
sample 14 at 340,679: expected #123456, got #2463eb, delta 18,47,149
sample 15 at 340,680: expected #ffffff, got #2463eb, delta 219,156,20

style.borderRadius=length:percent:
sample 8 at 44,44: expected #ffffff, got #123456, delta 237,203,169
sample 10 at 636,44: expected #ffffff, got #123456, delta 237,203,169
sample 12 at 44,676: expected #ffffff, got #123456, delta 237,203,169
sample 14 at 636,676: expected #ffffff, got #123456, delta 237,203,169

style.fontSize=length:px:
sample 1 at 40,164: expected #123456, got #ffffff, delta 237,203,169
sample 2 at 119,164: expected #123456, got #ffffff, delta 237,203,169
sample 4 at 80,143: expected #ffffff, got #123456, delta 237,203,169
sample 6 at 80,183: expected #123456, got #ffffff, delta 237,203,169

style.color=color:
sample 1 at 45,100: expected #123456, got #ffffff, delta 237,203,169
sample 2 at 50,80: expected #123456, got #1c3d5d, delta 10,9,7
sample 4 at 88,100: expected #123456, got #ffffff, delta 237,203,169
```

The complete stderr for every failure is preserved in `cell-proof-comparison.json`.

## Root causes

### 1. Border-width and border-color proofs combine three independent mismatches

The border fixture creates `width: 300px`, `height: 320px`, `background`, `borderColor` and `borderWidth`, but no `borderStyle` and no `boxSizing` (`scripts/cell-fixtures.mjs:780-799`). Its assertion ring assumes that the declared 300×320 is the outer border-box rectangle (`scripts/cell-fixtures.mjs:740-758`).

Current layout semantics do the opposite. `dui-layout` selects `BoxSizing::ContentBox` unless the model explicitly declares `boxSizing: border-box` (`crates/dui-layout/src/engine.rs:1956-1962`), and layout output sizes are documented as border-box sizes (`docs/en/layout.md:64`). The legacy adapter independently performs the same content-box conversion (`src/lib.rs:689-700`). For the 8px fixture this produces a 316×336 border box at x=20,y=20, not a 300×320 outer box. At 390×844 the fixture root is likewise 410×864 because `fill` plus one-sided 20px padding is content-box sizing. The manually exported legacy-mode bounds also show the target at 316×336, so this mismatch predates both the shared-layout path and GPUI 0.3.

There is also a paint-semantics mismatch. Shared painting currently treats absent `borderStyle` as `none` (`src/shared.rs:821-825`). That behavior was deliberately retained. A one-line experiment to treat absence as `solid` was rejected and is not in the working tree: `docs/en/source-model.md:693` says an absent property means “not specified” and has no new default, while the platform mapping text treats border width, color and style as separate concepts. Legacy GPUI's incidental behavior—painting a border when a width is present—is not enough evidence to redefine the model. If `borderWidth` alone is meant to imply visibility in the platform-union vocabulary, that needs an explicit source-model decision; otherwise the fixture must declare `borderStyle: solid` or expect no border.

Percentage edge widths are a third, separate problem. The legacy path rejects percentage edge lengths because GPUI absolute edge lengths do not accept them (`src/lib.rs:751-770`), and the shared paint helper only extracts absolute pixel lengths (`src/lib.rs:653-657`, `src/shared.rs:803-804`). Thus even a correct style default would not prove percentage border widths without an adapter-level resolution rule.

### 2. `rowGap` percentage assertions use the wrong axis under CSS gap semantics

`spacingAssertion` always resolves percentages against `viewport.width` (`scripts/cell-fixtures.mjs:335-338`), so the 40% `rowGap` fixture expects a 156px gap at 390×844. The shared-layout run places the second child at y=387.6: first end y=50 plus a 337.6px gap, which is 40% of the 844px viewport height. Current legacy mode also uses the height basis (second child y=379.5 after rounding).

CSS gap semantics resolve `row-gap` percentages against the container's block-axis content-box size when definite. The source model explicitly uses CSS Box Alignment terminology for `gap`/`rowGap` (`docs/en/source-model.md:664`). The height-based layout is therefore the plausible CSS-correct behavior, and the assertion appears to encode the wrong axis. Because the source model is a platform union rather than only CSS, slice 2 still needs an explicit normative confirmation before regenerating the oracle.

### 3. Percentage border radii are unsupported in the renderer, and the oracle also uses a non-CSS basis

The percentage-radius target has correct box geometry (300×320), but its corners remain filled. This is a real unsupported renderer case, not just a geometry mismatch. The legacy adapter converts only absolute radii and reports percentage radii as unsupported (`src/lib.rs:2179-2204` through `gpui_absolute` at `src/lib.rs:642-647`). Shared painting uses `px_length_value`, which drops fractions (`src/lib.rs:653-657`), so `corner_radii` receives zero (`src/shared.rs:669-695`).

The proof oracle is also not CSS-shaped: it resolves a 5% radius against the viewport width (`scripts/cell-fixtures.mjs:770-776`) rather than against the element's border-box dimensions. Slice 2 must either implement the exact percentage-radius semantics adapter-side or truthfully mark the cell unsupported; simply regenerating samples around the current zero radius would weaken the proof.

### 4. Font-size and color proofs are brittle legacy text-metric oracles

The font-size fixtures hard-code a 52px text height for a 32px font (`scripts/cell-fixtures.mjs:916-949`). That height matches the legacy GPUI element path's golden-ratio default line height (32×1.618≈51.8, rounded), not the shared `dui-layout` text contract. The shared GPUI measurer follows the shared `TextMeasurer` contract and uses shaped ascent/descent or a normal-line fallback (`src/shared.rs:271-311`, `src/shared.rs:341-397`). For the fixture the legacy text container is 52px high with the probe at y=72; the shared container is 38.4px high with the probe at y=58.4. The exact old edge samples therefore invert or move.

The shared paint path is not re-laying text out: it shapes once at the fragment's font size and paints at `node.y + fragment.baseline - ascent` so the shared-layout baseline is honored exactly (`src/shared.rs:963-981`; contract in `docs/en/layout.md:64`). The failures mean the old proof oracle depends on incidental GPUI element metrics, not that the fragments are being repositioned by GPUI.

`style.color=color` is additionally glyph-shape dependent: it samples five fixed points inside one rasterized letter `M` (`scripts/cell-fixtures.mjs:966-981`). Those samples depend on the selected font, fallback, glyph rasterizer and antialiasing. This was the only cell whose stderr differed between either GPUI 0.2 control and the GPUI 0.3 run, although both failed. A strict slice-2 proof needs a deterministic bundled-font/line-height contract, or assertions derived from shared `textLines` geometry rather than incidental glyph coordinates.

## Why this predates the upgrade

Relevant history in this branch ancestry:

- `c9ea7a842` (2026-12-01) introduced the initial GPUI cell fixtures and proofs.
- `e11832c60` (2026-12-02) replaced the renderer with the expanded-model/shared-placeholder implementation. That series added CSS sizing fallback behavior and explicit unsupported handling for percentage edge lengths and radii, after the original proof metadata.
- `35c75a401` (2026-12-04) moved the default viewer path to shared `dui-layout` boxes and text fragments.
- This slice's GPUI 0.3 upgrade started after those changes.

The pre-upgrade and hybrid GPUI 0.2 full-run comparisons confirm that history: GPUI 0.3 changed neither the passing set nor the failing set.

## Slice-2 decisions needed

1. When `boxSizing` is absent in a direct schema-v1 fixture, are `width`/`height` CSS-style content-box measurements, or did the original neutral GPUI fixtures intentionally mean outer border-box measurements? If the former, regenerate strict border assertions for content-box geometry or add explicit `boxSizing: border-box` where that is the intended case.
2. Does `borderWidth` alone imply a visible border in the platform-union vocabulary, or must a winning `borderStyle` be explicit? Do not encode the answer as a hidden adapter default.
3. Confirm the exact percentage basis for `rowGap`/`columnGap` in the neutral model. CSS evidence points to the corresponding content-box axis, making the current rowGap assertion stale.
4. Decide whether percentage border widths and percentage/elliptical border radii are implementable exactly in GPUI. Until implemented they should not be recorded as supported.
5. Define a deterministic text-proof contract: same bundled fonts on desktop and web, explicit root font size and line height where needed, and assertions based on shared `textLines` geometry rather than incidental legacy GPUI metrics.
6. Decide whether slice 2 should regenerate `rules/render/gpui.json` and the renderer docs from the truthful 349/377 strict-pass result, or first fix renderer/oracle defects and then regenerate. Do not leave the current 377/1382 claim unquestioned.
7. Put the standalone adapter build and at least a smoke proof under continuous validation, or accept that it will bitrot again outside the workspace checks. The pre-upgrade tree already failed to compile before this slice because of `TextStyle.overflow_wrap` drift.
8. Keep the strict assertions. Fixing this means correcting model semantics, renderer support, or proof generation; it does not mean loosening pixel tolerances or deleting inconvenient samples.
