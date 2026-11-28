# Mounted save-to-visible attribution

The reported wall clock starts immediately after a synchronous write to the project source file. The endpoint is the second animation-frame callback after the changed text is in a nonempty text range inside the viewport and the selected card contains the element hit at its center. This is a paint-inclusive upper-bound convention; the observer does not timestamp hardware presentation. The last marker of each run is pictured in the contact sheets. Chrome is the external measurement client.

## Measured on the same Boat VM

Linux 6.8 x86_64, four vCPUs, 7.8 GiB RAM, Chrome 151.0.7922.108 at DPR 1, Node 24.22.1, Rust 1.97.1. Instrumented release build of main 0234313be1325619abf88a34d38d9b38507963cc. The binary SHA-256 is f926d4b1a7e6aa44bd0b27e47dc7ec40be54ef73b110c8959a41166980d8f2ec. Each row includes the first edit after mount and nine subsequent saves. Only one width was mounted at a time. Mobile shadcn required a fresh viewer session and an initial scroll to bring the 403 card into the visible deck. All measured edits reached the visible marker and had a matching server patch. No screenshot was taken inside the timing window.

| Route and width | Saves | Save → upper bound median / p95 ms | First edit ms | Paired JSON encode + parse median ms | Median same-edit share |
|---|---:|---:|---:|---:|---:|
| dui.sh home 1440 | 10/10 | 182.22 / 888.15 | 888.15 | 3.98 | 1.96% |
| dui.sh home 390 | 10/10 | 95.60 / 115.25 | 108.15 | 3.13 | 3.43% |
| shadcn-admin /403 1440 | 10/10 | 173.26 / 722.46 | 722.46 | 0.224 | 0.12% |
| shadcn-admin /403 390 | 10/10 | 58.03 / 272.67 | 272.67 | 0.220 | 0.28% |

The HTML adapter re-extracted the home project. The TSX adapter incrementally parsed the single edited forbidden.tsx and reused 207 files. Median wire payloads were approximately 500 kB for HTML and 11 kB for shadcn. The selected desktop shadcn card spent a median 49.8 ms from parse completion to marker detection, followed by 88.2 ms to the second frame. Desktop dui.sh spent 48.6 ms and 70.3 ms in these two windows. Those windows include browser scheduling, observer and layout work. They do not isolate raster CPU time. The first desktop edit was considerably slower than the row median in each app; at ten samples the nearest-rank p95 equals the maximum. Per-edit sums and shares are computed before taking medians. Separately reported medians do not necessarily add up.

The JSON share covers `serde_json::to_vec` in the server’s actual patch response and `JSON.parse` in the browser for the same revision. The browser observer splits `Response.json()` into `Response.text()` and an explicit parse to isolate grammar parsing. This changes the decoding path and leaves UTF-8 conversion, copying, transmission, payload construction and GC outside the codec numerator. `DUI_HOT_TIMING` supplies the server's scan, extraction, patch diff, graph projection and publication spans. These spans are logical groupings; some contain JSON value construction. The experiment does not estimate the fraction of *all* object allocation or the E2E speedup of replacing archive JSON. It also does not compare serialization of whole files with these incremental patch responses.

Each browser observation records the revision, parse completion and changes in the mounted shadow tree. A current-edit server `hot-edit` line and wire encode with the matching revision are required for paired status. The write and browser event are compared on the same machine's epoch using the local high-resolution clock in each process; small cross-process clock skew is possible. Wire bytes and CPU span lengths do not use this clock alignment. Normal production source, discovered graph, patches and UI are used. Every mutation was in a temporary project copy. The server listened on loopback.

- [Per-save dui.sh telemetry](evidence/dui-site.json) · [Per-save shadcn telemetry](evidence/shadcn-admin.json) · [Computed distributions](evidence/summary.json)
- [Desktop mounted markers](evidence/mounted-1440.png) · [Mobile mounted markers](evidence/mounted-390.png)

## Earlier mounted-path measurements on the four public projects

These archived measurements give context for other source edits and viewer/build configurations. Pooling their samples with the new release traces would mix endpoints, product revisions and form factors. Values below are median / p95 milliseconds from file-write completion to mounted marker plus two animation frames.

| Archive and change | 1440 | 390 | Observed edits per width |
|---|---:|---:|---:|
| [shadcn-admin generated routes, forbidden screen](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/.github/pr-evidence/shadcn-generated-routes/save-to-visible.json) | 150.9 / 184.4 | 84.5 / 105.4 | 10/10 |
| [Store, users row callback, populated combined query state](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/.github/pr-evidence/store-render-callbacks/README.md) | 1346.8 / 2011.7 | 1065.2 / 1831.9 | 10/10; bare state 0/10 |
| [AstroPaper, home heading in the Astro source](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/.github/pr-evidence/astro-paper-mounted/README.md) | 1173.5 / 1245.7 | 964.9 / 1165.3 | 10/10 |
| [dui.sh static HTML, mounted home heading](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/.github/pr-evidence/html-intake/mounted.json) | 382 / 542 | 294 / 340 | 10/10 |

## Reproduce the two cascade-VM traces

Apply `python3 instrument.py /path/to/disposable/dui` at the pinned main revision, install the locked root and apps/canvas npm dependencies, and run `cargo build -p dui --release --locked`. Keep the source fixture on the same VM as the server and client. The homepage fixture is the checkout's site directory. The shadcn-admin revision is e16c87f213a5ba5e45964e9b67c792105ec74d26, with `--entry src/main.tsx`. Place Playwright Core 1.65.1 next to trace.mjs and run it once per JSON configuration. A minimal example follows.

```json
{"label":"dui-site","project":"/tmp/disposable/site","binary":"/tmp/checkout/target/release/dui","out":"/tmp/results/dui-site","file":"index.html","route":"/","needle":"Make the code the single source of truth for development and UI.","widths":[1440,390],"edits":10}
```

For shadcn use screen `route:/403`, file `src/features/errors/forbidden.tsx`, needle `>Access Forbidden<`, display `Access Forbidden`, and `mapArgs: ["--entry","src/main.tsx"]`. The program restores the edited file after each viewport and again on exit. collect.py reads the recorded directory layout for this run and writes the two contact sheets and per-edit statistics.
