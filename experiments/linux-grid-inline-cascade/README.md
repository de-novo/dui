## Linux grid, inline text and cascade calibration

Three default Boat Linux x86_64 VMs ran the independent grid, text and style jobs. A subsequent resume of the style VM tested the Rust selector adapter. All references came from headless Google Chrome on the same VM as the respective candidate. The browser patch version was not logged for this run. Results are geometry, matched node keys or computed color. No timings are compared across VMs.

| Comparison at 390 and 1440 | Passing / measured | Largest measured error |
|---|---:|---:|
| Fractional Taffy grid against Chrome, 1 CSS px tolerance | 72/72 | 0.0125 px |
| Rounded Taffy grid, same tolerance | 72/72 | 0.921875 px |
| Block paragraph and inline words, FreeType/RAQM at font size | 48/48 | 0.15625 px |
| Same text measured at 4×, scaled back | 48/48 | 0.11328125 px |
| Lightning CSS transformed stylesheet drawn by Chrome, exact color | 224/224 | — |
| Lightning CSS normalized selectors + independent css-select matcher, specificity, importance and source order | 194/224 | — |
| Same independent matcher plus named-layer ordering | 224/224 | — |
| Follow-up, Rust selectors 0.41.0 via scraper 0.29.0, exact matched element keys | 40/46 | 3 distinct selectors rejected |

Grid covers fractional fr, fixed and percentage tracks, auto placement, a two-column span, two container widths per viewport and three gaps. Each case compares all four rectangle components for five children. The Rust probe uses Taffy 0.15.1 (MIT), defaults off, grid and taffy_tree enabled. Its three transitive packages are smallvec (MIT or Apache-2.0), slotmap (Zlib) and build-only version_check (MIT or Apache-2.0).

Text covers three Latin strings, accented characters, regular/bold inline spans, two font sizes, normal space wrapping and adjacent positive block margins. The two approaches matched every line assignment. Geometry includes word widths, horizontal positions, line indices, paragraph height and paragraph top. The Linux font files were DejaVu Sans and DejaVu Sans Bold, measured using Pillow 13.0.0 with RAQM. SHA-256 prefixes were ae7b7855e115 and 5c1247acef7f respectively. The contact sheets paint measured positions in Chrome. Font fallback, mixed-direction runs, glyph rasterization and general inline formatting remain outside this result.

The color suite uses 14 selectors, two declaration orders, normal/important competing declarations and layered/unlayered author styles. Width repeats check consistency. The higher-specificity winner can lose to a later layer. Adding named-layer precedence recovered 30 observations over both widths. The compiled-stylesheet control uses Chrome's own matching and cascade. The independent matcher receives selectors normalized individually by Lightning CSS. Only the tested author-origin color declarations are scored.

The Rust follow-up crosses 23 selectors with both widths and compares the complete set of marked element keys. Relative :has(), forgiving selector lists and sibling combinators passed the tested cases. All three filtered nth-child / nth-last-child forms were rejected by the scraper adapter at parse time. Each failed at both widths. Report these as unsupported for this adapter. No conclusion about every direct selectors embedding follows, and the full HTML parser stack is only a test harness.

## Reproduce

Run the following on Linux with Google Chrome, Cargo, Node, Python, Pillow with RAQM, and DejaVu Sans installed. The local file captures are explicit verification. The raw case data and labeled PNGs are in evidence.

```sh
cargo build --release --locked
python3 grid.py
python3 inline.py
npm ci
node cascade.mjs
python3 cascade.py
(cd selector-followup && cargo build --release --locked && PYTHONPATH=.. python3 check.py)
```
