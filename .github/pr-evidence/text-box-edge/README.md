# Trimming text through block children

A block can request a trim even when another block holds its first or last line. Previously dui reported this as unresolved and left the inner lines at full height. The fix follows each side to its own line, measures the edge in that line's font and updates both the sizing and drawing records. It preserves trims already applied by a nearer block.

The [CSS Inline 3 rules](https://drafts.csswg.org/css-inline-3/#text-box-trim) distinguish a trim request from its inherited edge. Padding or a border between a line and the requesting block stops that side. The request does not cross a flex, grid or table formatting context.

## Measured results

Section heights and the next block's position matched Chrome in **16 of 80** cases before and **80 of 80** after. The 16 controls that matched beforehand stayed byte-identical in their image bands. The model and Chrome reference did not change.

| Viewport | Matching heights before | After | Neighborhood marks before | After | Same-coordinate differences above 24 after |
| --- | ---: | ---: | ---: | ---: | ---: |
| 390×844 | 8/40 | 40/40 | 412,931 | 0 | 3,244 |
| 1440×920 | 8/40 | 40/40 | 1,601,531 | 0 | 3,244 |

Both comparisons use the [existing image differ](../../../adapters/render-gpui/scripts/picture-diff.mjs). The neighborhood metric uses the repository threshold of 24. Across the five pages per viewport, 8,834 pixels still differ at identical coordinates with no tolerance. All differences above 24 are in the glyph area between x=20 and x=79. The figures do not establish pixel equality or cover multicolumn fragmentation or vertical writing.

## What the browser proved

[Chrome for Testing](version) accepted `auto`, `text`, `text text`, `text alphabetic`, `cap text`, `cap alphabetic`, `ex text` and `ex alphabetic`. The single `text` and the pair specify the same model value. The probe checked all 20 over/under pairs and individual keywords. Chrome rejected all the ideographic pairs. No support rows changed.

The [five sheets](groups.json) each have eight rows in source order. The blue block shows the section height. The green strip immediately follows it in normal flow. The slot around each pair is 100px high to isolate neighboring tests. The box-shaped glyphs come from the repository's [cell-optical fixture](../../../adapters/render-web/fixtures/cell-fonts/NOTICE). Its cap height is 0.7em and its x-height is 0.5em. The test hard-links that file into the temporary HTML folder, with optical sizing disabled.

- **Edges** covers every accepted spelling. The requested 30px face on a 60px line gives heights of 30, 30, 30, 27, 24, 21, 18 and 15px.
- **Cascade** starts with a parent edge of `cap alphabetic`. The rows cover omission, inheritance, a custom property holding `ex text`, initial, unset, a full reset, trim alone and an edge alone.
- **Sides** covers omission, none, start, end, both, a different edge on the child, an independent child trim and a smaller child font.
- **Stops** separates top padding, a bottom border, two padded sides, flex, grid, a child's own trim inside padding, flow-root and zero padding.
- **Flow** covers nesting, siblings, hidden and absolutely positioned siblings, an empty block, a forced break, direct text and an untrimmed middle line.

## Replay

Use the locked Node dependencies, Node 26, Rust and Chrome for Testing on macOS. From the repository root run

```sh
DUI_CHROME=/absolute/path/to/chrome-headless-shell bash .github/pr-evidence/text-box-edge/replay.sh
```

The script prints a temporary directory containing the compiled HTML, model trees, Chrome observations, GPUI geometry and full images. The CLI maps the same pages Chrome loads, then expands them at both viewport sizes. For the original behavior run the replay script at the [before revision](before-head). The [after revision](after-head) identifies the code used to draw the corrected images. The two captures used identical browser pictures and expanded root models.

Run `node .github/pr-evidence/text-box-edge/check.mjs` to check the stored images and measurements without a build. Each clip cycles through the five groups above. For each group it shows the Chrome reference, the previous GPUI result and the corrected GPUI result for one second each. The PNGs are the unaltered capture output.

[Phone clip](390x844/compare.mp4) · [Desktop clip](1440x920/compare.mp4) · [Before rows](before-rows.tsv) · [After rows](after-rows.tsv) · [Before screens](before-screens.tsv) · [After screens](after-screens.tsv)
