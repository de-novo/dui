# Web fixtures for the platform style registry

Each of the 16 neutral IDs has one source fixture, a Chrome reference, a negative control and a production card drawn from the v1 model. Extraction used dui 0.2.0-dev+6ab55b39ea1b on the Mac. The opt-in captures used Boat Linux x86_64, Chrome 151.0.7922.108, Node 24.22.1, DPR 1, light scheme and reduced motion. No Korean-specific font was found on the VM. The tests exercise the existing web pipeline; native adapters and pixel changes attributable to a future wrapper remain unmeasured.

**13/16 passed model checks and 12/16 passed all their designated assertions.** Rows marked “record” have no pixel similarity gate. On “align” rows the preregistered limit was under 5% of the 360×300 crop with any RGB channel differing by more than 20. All rows require nonblank controls and a discriminating negative twin. These are row-level diagnostics. Percentages below describe the crop, not the entire viewport.

| Meaning | Model | Pixel gate | 390 mismatch | 1440 mismatch | Failed checks |
|---|---|---|---:|---:|---|
| flow.block | pass | align | 0.00% | 0.00% | — |
| flow.inline | pass | align | 0.00% | 0.00% | — |
| layout.axis | pass | align | 0.00% | 0.00% | — |
| layout.grid | fail | record | 10.97% | 11.06% | span-not-encoded |
| layout.overlay | pass | align | 5.63% | 5.63% | pixel-align-390, pixel-align-1440 |
| text.run | pass | align | 2.60% | 2.60% | — |
| image.fit | fail | record | 1.42% | 1.42% | object-fit-unresolved |
| control.edit | pass | record | 1.23% | 1.23% | — |
| control.action | pass | record | 0.89% | 0.89% | — |
| list.items | pass | record | 4.24% | 4.24% | — |
| scroll.axis | pass | record | 0.00% | 0.00% | — |
| navigation.destination | pass | record | 0.58% | 0.58% | — |
| style.winner | fail | align | 18.29% | 18.29% | important-color-wins, important-padding-wins, nonblank-card-390, pixel-align-390, nonblank-card-1440, pixel-align-1440 |
| style.default | pass | record | 2.18% | 2.18% | — |
| length.resolve | pass | record | 2.62% | 1.07% | — |
| paint.order | pass | align | 0.00% | 0.00% | — |


Grid lost column span, the image lost object-fit, and important declarations remained unresolved. Overlay retained its asserted position fields but missed the crop threshold. For the text fixture, wrapping is scored from measured block height divided by its explicit line height. Its plain block has no padding or border; counting client rectangles of the block itself would return one even when the text wraps.

[390 plate](evidence/plate-390.png) · [1440 plate](evidence/plate-1440.png) · [per-check results](evidence/results.json) · [browser observations](evidence/observations.json). Each plate shows the first 92 pixels of the crop for visual inspection. Scores use all 300 rows.

## Commands

From the repo root, after `npm ci` and `npm ci --prefix apps/canvas` so `crates/dui/build.rs` can run TypeScript 7 and Vite:

```sh
cargo build -p dui
cd experiments/run39-rule-fixtures
npm ci --ignore-scripts
node prepare.mjs
node extract.mjs ../../target/debug/dui
node capture.mjs
node score.mjs
```

`prepare.mjs` writes `source/pkg/src/*.tsx`, the matching CSS, `source/oracle/*.html`, the negative twins, and a 32×24 PNG (`source/oracle/mark.png`, SHA-256 `f17ca3b4efc36b728947cce68a1f00b1c4c35c00846ba71ff8008ccff7de29f9`). `extract.mjs` writes `bundle.js` and `evidence/models`. `capture.mjs` is the Chrome driver. It binds the file server and the DevTools port to 127.0.0.1 only. `score.mjs` reads `evidence/extract.json` and, when present, `evidence/observations.json`.
