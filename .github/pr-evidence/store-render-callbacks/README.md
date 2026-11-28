# Store row callbacks in a mounted route card

The pinned store’s production desktop page shows a users table with 20 rows and eight named headers. Its mobile page shows a list of those same 20 people. In a fresh run the populated candidate mounts all 20 identities in source order through both the computed desktop columns and the mobile callback. Header controls, role/status presentation and responsive layout are still incomplete. It displays both layouts at both sizes. The Chrome reference displays one per width. These rows fail the full content gate independently of pixel similarity. Bare map alone reaches no populated user rows.

| Revision | Inputs | Width | Ordered table names | Ordered mobile-template names | RGB within 2 | Visible saves | Median / p95 ms |
|---|---|---:|---:|---:|---:|---:|---:|
| before | bare | 1440 | 0/20 | 0/20 | 45.43% | 0/10 | — |
| before | bare | 390 | 0/20 | 0/20 | 34.54% | 0/10 | — |
| before | layout + query state | 1440 | 0/20 | 0/20 | 44.38% | 0/10 | — |
| before | layout + query state | 390 | 0/20 | 0/20 | 23.62% | 0/10 | — |
| own | bare | 1440 | 0/20 | 0/20 | 45.43% | 0/10 | — |
| own | bare | 390 | 0/20 | 0/20 | 34.54% | 0/10 | — |
| own | layout + query state | 1440 | 20/20 | 20/20 | 25.57% | 10/10 | 1,150.5 / 1,330.2 |
| own | layout + query state | 390 | 20/20 | 20/20 | 11.08% | 10/10 | 887.0 / 1,150.9 |
| combined | bare | 1440 | 0/20 | 0/20 | 44.78% | 0/10 | — |
| combined | bare | 390 | 0/20 | 0/20 | 28.90% | 0/10 | — |
| combined | query state | 1440 | 20/20 | 20/20 | 24.86% | 10/10 | 1,346.8 / 2,011.7 |
| combined | query state | 390 | 20/20 | 20/20 | 11.64% | 10/10 | 1,065.2 / 1,831.9 |

## What was measured

- **before** uses the #454 parent at `677b768`. **own** uses the callback implementation at `431d431`. **combined** adds the separate scoped provider implementation from `2a51e14` in a measurement-only merge. The combined route shows its Users heading on bare map. The query result remains external because the application obtains users and accounts through its asynchronous data adapter. The configured run supplies those two real public demo responses and the completed waiting state using archive `sourceInputs`. The isolated branch and its parent additionally need the layout and width defaults. The source model itself is byte-identical between bare and configured runs for each commit.
- All Linux builds and measurements ran on the same four-core, 8 GiB Boat VM. The Chrome reference ran the pinned project’s own production build. The candidate ran ordinary browserless `dui map <project>`, then `dui serve` on the resulting archive. Chrome acted as an outside observer. Each map produced 32 source-model screens and 499 components. The run reports 31 planned route pairs.
- Each pixel comparison used a fresh 1440×920 or 390×844 page at device scale 1. The observer put the actual mounted card in browser fullscreen, retained its shadow tree, checked all four edges and logical dimensions, and compared its unscaled screenshot with the reference. The combined bare desktop card initially reported 1438×918.72 during fullscreen transition. A fresh run with a longer settling interval passed at 1440×920. Both the rejected geometry and the successful retry are preserved. Tolerance is measured independently for the three RGB channels. Alpha is ignored. An em dash indicates a failed image-geometry gate. The raw JSON preserves diagnostics.
- Ten synchronous local saves edited the two JSX text positions inside the real desktop and mobile user-name callbacks. The marker had to appear with the first upstream user's full name in a visible span inside the selected card. Timing starts at file-write completion and ends after two animation frames. Independent pages observed the same saves; the timeout is six seconds. A dash indicates no observed sample. Percentiles across reflected saves use nearest rank. Medians across an even number of reflected saves use the mean of the two central samples. These debug timings include viewer work and video recording.
- The independent fixture uses differently named inventory rows, a named mobile callback and a callback nested inside computed column records. A bare map of a Vite entry that mounts the fixture showed **Stock Cedar** and **Stock Quartz** in the table and list on desktop and mobile. See [measurements](inventory.json), [desktop](inventory-1440.png), and [mobile](inventory-390.png).
- [Pinned upstream](https://github.com/shadcnstore/shadcn-dashboard-landing-template/tree/148234476980e909d85cd857f4e25ad3407c01bc) · [License](https://github.com/shadcnstore/shadcn-dashboard-landing-template/blob/148234476980e909d85cd857f4e25ad3407c01bc/LICENSE) · [Native content checks](native.json) · [Binary and model hashes](provenance.json) · [Machine summary](summary.json)

## Captures

| Verified path | Desktop | Mobile |
|---|---|---|
| Chrome production reference | [PNG](reference-1440.png) | [PNG](reference-390.png) |
| Before callbacks, populated | [PNG](before/fixture-card-1440.png) | [PNG](before/fixture-card-390.png) |
| Callback branch, bare | [PNG](own/bare-card-1440.png) | [PNG](own/bare-card-390.png) |
| Callback branch, populated | [PNG](own/fixture-card-1440.png) · [Video](own/fixture-1440.mp4) | [PNG](own/fixture-card-390.png) · [Video](own/fixture-390.mp4) |
| Combined with provider, bare | [PNG](combined/bare-card-1440.png) | [PNG](combined/bare-card-390.png) |
| Combined with provider, query state only | [PNG](combined/fixture-card-1440.png) · [Video](combined/fixture-1440.mp4) | [PNG](combined/fixture-card-390.png) · [Video](combined/fixture-390.mp4) |

## Reproducing the integration tree

The [Git bundle](integration.bundle) contains the measurement-only merge object and its conflict resolutions. With commits `431d431` and `2a51e14` already fetched, run `git bundle verify integration.bundle`, then `git fetch integration.bundle refs/heads/local/461-provider`. The resulting `FETCH_HEAD` is `0e5d210d3b023e715b5c94f1651de2e8498baf54`. Neither parent branch was changed by that merge.
