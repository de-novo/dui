# H3 invalidation inputs

Inputs for a later same-machine paired comparison. No timing run was started. The workload is the four mounted edit projects already measured under [incremental routes](../../incremental-routes/README.md) and [mounted attribution](../../model-efficiency/trace/README.md). Counts below were recomputed from the raw sample arrays.

The historical best incremental lanes met 66 ms on 45 of 80 saves. All 80 of those saves showed the marker and matched the full-model check. The other 35 are threshold misses, and on these lanes the first save is the nearest-rank p95 in every width group. They are not the visibility failures in the static `view` control.

## Four project revisions

| Project | Revision | Edited file | Kind | Screen | Needle | Display |
|---|---|---|---|---|---|---|
| dui-site | `0234313be1325619abf88a34d38d9b38507963cc` `site/` | `index.html` | HTML document text | `route:/` | the heading sentence | same text |
| AstroPaper | `217c4e3362aa481951a6e1cc8ebde4a468f1074c` | `src/pages/index.astro` | Astro page source | `route:/` | `Mingalaba` | `Mingalaba` |
| shadcn-admin | `e16c87f213a5ba5e45964e9b67c792105ec74d26` | `src/features/errors/forbidden.tsx` | TSX JSX text | `route:/403` | `>Access Forbidden<` | `Access Forbidden` |
| shadcn-store | `148234476980e909d85cd857f4e25ad3407c01bc` | `features/users/users-page.tsx` | TSX quoted `title` attribute | `route:/users` | `title="Users"` | `Users` |

dui-site is the product site tree at the same commit as the extractor and renderer pin. It is not a fourth upstream repository. Admin is mapped with `--entry src/main.tsx`. Store has no map entry argument. Astro's edited file is the page source. Its route shard also reads that pin's prerendered `dist` HTML. The recorded Astro archive has 45 components and the store archive has 32 screens.

Each save writes the original file with the display substring replaced by `Trace {width} {index}` (`01` through `10`). Saves are not stacked edits. The original bytes are restored after the width. One width is mounted at a time: 1440×920 and 390×844 CSS pixels, device scale 1. The clock starts when the synchronous write returns and stops at the second animation-frame callback after the new text range is visible and its center hits the selected card. Chrome 151.0.7922.108 was the observer.

## Eight width groups

Nearest-rank p95 with ten samples is the maximum. A null `totalMs` is a miss and is omitted from median and p95, so those rows do not support an all-attempt percentile. The best and full rows below all have ten timed samples.

Best lane is static `deck` or TSX `direct`. Full lane is the paired full extraction in the same study. Median / p95 are milliseconds. `≤66` counts every attempt.

| Group | Best median / p95 | Best ≤66 | Best misses | Full median / p95 | Full ≤66 |
|---|---:|---:|---|---:|---:|
| dui-site 1440 | 167.532 / 1099.750 | 0/10 | 1–10 | 214.535 / 1103.050 | 0/10 |
| dui-site 390 | 86.955 / 139.656 | 1/10 | all except 6 | 127.454 / 150.341 | 0/10 |
| AstroPaper 1440 | 348.180 / 2339.390 | 0/10 | 1–10 | 865.508 / 2033.535 | 0/10 |
| AstroPaper 390 | 52.142 / 101.986 | 9/10 | 1 | 447.899 / 565.985 | 0/10 |
| shadcn-admin 1440 | 37.666 / 436.088 | 9/10 | 1 | 362.636 / 483.774 | 0/10 |
| shadcn-admin 390 | 41.103 / 75.233 | 9/10 | 1 | 302.563 / 311.290 | 0/10 |
| shadcn-store 1440 | 55.020 / 93.516 | 9/10 | 1 | 1870.007 / 1937.700 | 0/10 |
| shadcn-store 390 | 55.664 / 82.838 | 8/10 | 1 and 2 (66.514) | 1750.152 / 1771.266 | 0/10 |

Visible and paired are 10/10 on every best and full cell. Full-model agreement is also 10/10 there. Static agreement is the per-edit SHA-256 of the serialized v1 model and published graph against the full lane's same index. TSX agreement is `audit.exact` and `audit.routeExact` from a fresh map after the timed loop. The archived TSX files do not contain `streamExact`.

The static `view` lane is a negative control, not the best lane. At 390 both apps have `visible` 1/10, `paired` 1/10, and nine null durations. Their published median and p95 are that one successful sample. The model and graph digests still match the full lane on all ten edits, including the nine missed markers.

## Live render calls

The incremental traces record the canvas hook. Static `renders` is the invocation list. TSX `renderCalls` is that length, and `renderedRoots` is the unique set. Those two numbers differ when one root is invoked twice. The attribution traces have no render list, so they support no render-call check.

| Group | Best calls and roots | Full calls |
|---|---|---:|
| dui-site 1440 | 1, `index.html#document` | 5, including that document |
| dui-site 390 | 1, `index.html#document` | 1, the same root |
| AstroPaper 1440 | 1, `astro:/` | 45, including `astro:/` |
| AstroPaper 390 | 1, `astro:/` | 1, `astro:/` |
| shadcn-admin 1440 and 390 | 1, `src/features/errors/forbidden.tsx#ForbiddenError` | 29 calls, 25 unique roots, selected root included |
| shadcn-store 1440 and 390 | 1, `next-app-router:/users#route` | 32 route roots, users route included |

On the static 390 groups the full and best lanes already make one live call. A call-count drop is desktop evidence for those two apps. Admin's best-lane root equals the changed component. Store's best-lane root is the route shell. The changed component is `features/users/users-page.tsx#UsersPage`, and the direct lane's affected screen is `route:/users`. Requiring the rendered root id to equal the edited component id rejects the recorded store behavior.

Admin's full lane names six affected screens. The fresh map's expected screen is only `route:/403`. Model equality still holds. Store's full lane names only `route:/users` and still renders 32 roots. The server affected set and the client call set are different facts.

## What the attribution traces can and cannot supply

[dui-site.json](../../model-efficiency/trace/evidence/dui-site.json), [shadcn-admin.json](../../model-efficiency/trace/evidence/shadcn-admin.json), [astro/result.json](../../model-efficiency/trace/evidence/astro/result.json), and [store/result.json](../../model-efficiency/trace/evidence/store/result.json) share the pre-edit archive hashes with the incremental files. They support visible, paired, median, and p95 for their own sample counts: ten edits for dui-site and admin, five for the final Astro and store runs. They have no per-edit model digest, graph digest, audit, or render list.

They are not the full-invalidation arm. Admin's attribution parsed one file and reused 207. Store's parsed one file and reused 259. The forced full lanes parsed 208 and 260. dui-site attribution parsed five files on nine desktop edits and one file on edit 4. Astro's first attempt, [astro/initial.json](../../model-efficiency/trace/evidence/astro/initial.json), missed one desktop marker. Its p95 is successful-only and was not pooled by the original study.

## Baseline files

Best incremental:

- [dui-site-deck.json](../../incremental-routes/static/evidence/dui-site-deck.json)
- [astro-paper-deck.json](../../incremental-routes/static/evidence/astro-paper-deck.json)
- [admin-direct.json](../../incremental-routes/tsx/evidence/admin-direct.json)
- [store-direct.json](../../incremental-routes/tsx/evidence/store-direct.json)

Full extraction:

- [dui-site-full.json](../../incremental-routes/static/evidence/dui-site-full.json)
- [astro-paper-full.json](../../incremental-routes/static/evidence/astro-paper-full.json)
- [admin-full.json](../../incremental-routes/tsx/evidence/admin-full.json)
- [store-full.json](../../incremental-routes/tsx/evidence/store-full.json)

Pre-edit archive SHA-256 values, shared by both studies: dui-site `a34ba41038ff459f0c8ddbe68e48b938c9f456898bb43ec9daf626bb416e5b16` (4,246,536 bytes), AstroPaper `714e13842cacb8b25fe7b2a5a55c8274ce6047e10c70ee1cac0663f84dae55bc` (15,642,613 bytes), admin `01ec99c98adb98d279a0d837b9105e5f9a75ca2359c5fb3c415591da32063fbd` (3,771,971 bytes), store `c808f2435d4162e36e873f152f2bfae33b906a8e3e8c4fd7d76df299e781281a` (7,581,348 bytes).

Recorded release binary SHA-256 values are `1d275623a3a12970eb9ae02cbe5c05134fb619b506ee1c47bc3149084877f0bf` for static full, route, graph, and view; `15149947c5738f16f85a3fce37486b3fe4a6566ada692ae10657f9aab1a65e21` for static deck; `185f8c172b3a05c88443f7aade35add482bb4c65307401704e5e8be001ced055` for TSX direct; and `f926d4b1a7e6aa44bd0b27e47dc7ec40be54ef73b110c8959a41166980d8f2ec` for the attribution build. The TSX full and shard binary hash is not in the signed-in record. Historical best and full therefore were not the same binary.

## Same-machine pair

A new pair has to run both arms on one machine, in the same edit order, with first saves separated from later saves. These historical numbers do not name a sandbox, so they cannot be the other arm of that pair. Static and TSX also used different miss deadlines, 7000 ms and 6000 ms. The best and full rows were not censored. A new pair still needs one shared deadline.

Inherited, shared, and unrelated style edits are not in these traces. Their denominator is absent.

The already-running research sandbox `dui-render-web` (`bx_8n7e9nby`) was read and left running. No other sandbox was started, resumed, stopped, or entered. Node v24.22.1, Rust 1.97.1, and Chrome 151.0.7922.108 are present there. AstroPaper is a clean checkout of `217c4e3362aa481951a6e1cc8ebde4a468f1074c` with 45 dist HTML files and the heading needle. The dui clone contains the pinned commit object, and that commit's `site/index.html` contains the heading, but its working tree is `b0c4817e68d9964ebc19e0966b1effeda54b9420` with a modified `crates/dui/src/viewer/hot_reload.rs` and untracked experiment directories. Its release binary is `c82cdc28565e339032dc6549efc360988311d62cf5ee364d4c93127ffd55de59`, which matches none of the recorded hashes. shadcn-admin and shadcn-store checkouts were not in the inspected cache. Playwright Core 1.65.1 was not checked. Those missing pins block a fair rerun from this disk.

Machine-local paths are not part of the workload. Reproduce from the revisions, project-relative files, and archive hashes above.
