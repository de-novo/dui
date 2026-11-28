# Default query samples on the pinned shadcn-store users screen

Both release builds ran bare `dui map <project>` on the same Boat Linux x86_64 VM with the same MIT-licensed [upstream checkout](https://github.com/shadcnstore/shadcn-dashboard-landing-template/tree/148234476980e909d85cd857f4e25ad3407c01bc). The checkout retained TypeScript 6.0.3 and its production build. The archives contain 32 source-model screens and 499 components. The CLI separately planned 62 cells for 31 concrete screen paths without a browser. Both archives omit `source-inputs.json`. The runs used neither application credentials nor fixture overrides.

| shadcn-store `/users` | Chrome reference | Model before → after | Row edits visible | Save → display median / p95 | Within 2 before → after |
| --- | --- | --- | --- | --- | --- |
| 1440×920 | 20 rows in one table | 0 → 3 table rows, 0 mobile items | 0/10 → 10/10 | 317.15 / 366.6 ms | 45.43% → 45.33% |
| 390×844 | 20 mobile list items | 0 → 3 mobile items, 0 visible tables | 0/10 → 10/10 | 278.6 / 324.9 ms | 34.54% → 34.54% |

The source declares the resource key, local adapter, pagination shape, and fields pushed into its seeded collection. The model uses that evidence to generate three synthetic records. It identifies the adapter as a context candidate used by the same component. The query slot carries `origin: inferred` and a source-located diagnostic. Unsupported fields include account name, plan, status and creation date. The upstream application generated 20 different records on this page. The default archive exercised no data source, generator, JavaScript callback, or type checker. Chrome ran separately as a reference and as an observer of the mounted model.

All three sample names appeared once and in source-sample order in the visible desktop or mobile layout. The per-channel RGB thresholds compare the complete unscaled fullscreen card with Chrome at identical dimensions. The four corners had to hit the card and its shadow markup had to stay unchanged through capture. Exact RGB agreement was 0% at both sizes. The screen still differs substantially in layout, styling, controls, and data. These pixel scores do not establish visual parity.

Ten source file writes changed both row callbacks. The probe checked the first synthetic row for the new text and an on-screen rectangle in the selected mounted shadow root, then waited for two animation frames. The deadline was 6 seconds for every save. With zero visible rows in the baseline, all baseline trials missed. Each run restored the checkout. The median uses the two middle observations; nearest-rank p95 is the maximum of ten. M1 handled coordination and artifact transfer. Rust compilation, upstream installation and build, mapping, Chrome, video, and timing ran on Boat.

| Inputs | Revision |
| --- | --- |
| Source sample implementation | `a60b2261f18d05ad93611f3f6f079f362ffb5e63` |
| Responsive baseline including provider and callback support | `3709d0e9839fb2693aca5487a0fee7acda608117` (product sources identical to `8449b9b`) |
| Combined source used for the after release binary | `dfa18c2b60c45dc4babafaa4a0c4be97e0304eb6` |
| Chrome | 151.0.7922.108, Linux x86_64 |
| Runtime samples | None supplied in either run |

The [integration bundle](integration.bundle) preserves the combined commit. In a clone containing both parent branches, run `git fetch ./integration.bundle refs/heads/sample-evidence` from this directory, then inspect `FETCH_HEAD`. All 196 tracked Rust, Cargo, schema and canvas inputs in the measured working tree matched that commit. The before/after directories contain binary and model SHA-256 digests, the two selected query slots, visibility probes, video metadata, and all timing samples.

| Viewport | Chrome | Before | After | Ten-save recording |
| --- | --- | --- | --- | --- |
| 1440×920 | [Reference](reference-1440.png) | [Card](before/bare-card-1440.png) | [Card](after/bare-card-1440.png) | [Before](before/save-1440.mp4) · [After](after/save-1440.mp4) |
| 390×844 | [Reference](reference-390.png) | [Card](before/bare-card-390.png) | [Card](after/bare-card-390.png) | [Before](before/save-390.mp4) · [After](after/save-390.mp4) |

[Machine-readable summary](summary.json) · [Query provenance](after/provenance.json) · [Pixel and visibility observations](after/pixel-results.json) · [Individual saves](after/live.json)
