# Paired saves for the remaining three workloads

Same host, extractor, and renderer as [the dui-site pair](../invalidation-paired/README.md). The release binary is that run's scratch build, sha256 `4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c`. `drive.sh` does not compile and does not write into `/home/user/dui` or the AstroPaper donor checkout.

The route lane is still the pinned file-closure policy, including a global refresh for any CSS edit. It is not the later shard extractor in `experiments/incremental-routes`. Full redraws every mounted card. Neutral keeps changed component facts, inherited descendants when a style declaration changed, and shared importers. A stylesheet stays opaque.

Each workload uses the manifest pin, project entry, and mounted screen:

| Workload | Revision | Entry | Screen | Edit |
|---|---|---|---|---|
| AstroPaper | `217c4e3362aa481951a6e1cc8ebde4a468f1074c` | project directory, existing dist | `route:/` | `Mingalaba` in `src/pages/index.astro` |
| shadcn-admin | `e16c87f213a5ba5e45964e9b67c792105ec74d26` | `--entry src/main.tsx` | `route:/403` | `>Access Forbidden<` |
| shadcn-store | `148234476980e909d85cd857f4e25ad3407c01bc` | no `--entry` | `route:/users` | `title="Users"` |

Saves are not stacked. The marker is `Trace {width} {index}` and the original bytes return after each save. One width is mounted at a time, 1440×920 then 390×844, device scale 1. The clock is the synchronous write return through the second animation frame after the marker's text range is visible and its center hits the selected card. A fresh `dui map` hash is compared with the watcher snapshot after that window. A missed marker stays a null duration and is left out of the percentile.

`drive.sh support <workload>` is one full-lane desktop save. A text loop refuses to start unless that result exists, every sample shows the marker, and the fresh model agrees. shadcn-admin is the one exception: its support save shows the marker, but the watcher snapshot drops four project-asset diagnostics that a fresh `dui map` still emits (`./data/convo.json`, `./convo.json`, `./assets/dashboard-dark.png`, `./assets/dashboard-light.png`). The loop still runs, and `score.py` leaves `visibleModelAndChangedCardsAgree` false while `modelAgrees` is false. Diagnostics are not removed from the hash. Historical shard code is not compiled into this binary. The product Astro text reconciliation and TSX watcher are the changed-source path. The route lane is unchanged.

A cold `dui map` of AstroPaper passes no source state, so it treats the edited page as the baseline and keeps the prerendered `Mingalaba` text. The watcher still has the pre-edit state and patches that one text node. The fresh check therefore runs the same built `astro-model.mjs` with the baseline state saved from the first map. Empty arrays and objects are omitted on both sides before the hash, matching the Rust model's serialization. That oracle is not a different invalidation policy.

## Measured on bx_8n7e9nby

One host, Chrome 151.0.7922.108, deadline 7000 ms, threshold 66 ms. The release binary SHA-256 is `4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c` and `binaryAgrees` is true. Each base archive hash matches the manifest: AstroPaper `714e13842cacb8b25fe7b2a5a55c8274ce6047e10c70ee1cac0663f84dae55bc` (15,642,613 bytes), shadcn-admin `01ec99c98adb98d279a0d837b9105e5f9a75ca2359c5fb3c415591da32063fbd` (3,771,971 bytes), shadcn-store `c808f2435d4162e36e873f152f2bfae33b906a8e3e8c4fd7d76df299e781281a` (7,581,348 bytes). Every text sample was visible, so every percentile below includes all ten durations. `visibleModelAndChangedCardsAgree` still requires a visible marker, `modelAgrees`, and the same changed-card ids as the full lane.

Median / nearest-rank p95 are milliseconds. `≤66` counts every attempt.

| Group | Full median / p95 | Full ≤66 | Route median / p95 | Route ≤66 | Neutral median / p95 | Neutral ≤66 |
|---|---:|---:|---:|---:|---:|---:|
| AstroPaper 1440 | 974.793 / 1199.383 | 0/10 | 890.514 / 1111.857 | 0/10 | 1047.363 / 1115.718 | 0/10 |
| AstroPaper 390 | 400.969 / 455.220 | 0/10 | 343.179 / 354.037 | 0/10 | 338.427 / 375.797 | 0/10 |
| shadcn-store 1440 | 268.659 / 472.073 | 0/10 | 191.651 / 262.752 | 0/10 | 249.430 / 262.291 | 0/10 |
| shadcn-store 390 | 174.285 / 182.517 | 0/10 | 146.132 / 153.160 | 0/10 | 152.220 / 154.783 | 0/10 |
| shadcn-admin 1440 | 105.544 / 486.303 | 0/10 | 106.668 / 570.930 | 0/10 | 103.005 / 540.004 | 0/10 |
| shadcn-admin 390 | 44.725 / 57.516 | 10/10 | 48.076 / 60.911 | 10/10 | 48.245 / 56.839 | 10/10 |

AstroPaper and shadcn-store have `modelAgrees` 10/10 on all three lanes. All 40 paired comparisons for each of those workloads have `visibleModelAndChangedCardsAgree` true, transition `same`, and no stale or extra changed cards. None of those 120 samples is at or below 66 ms, so the threshold result is the same on every lane.

shadcn-admin has `modelAgrees` 0/10 on all three lanes. All 40 paired comparisons have `visibleModelAndChangedCardsAgree` false and transition `same`. The fresh map keeps four project-asset diagnostics the watcher drops, on every full-lane sample: `./data/convo.json`, `./convo.json`, `./assets/dashboard-dark.png`, `./assets/dashboard-light.png`. The 390 clock is at or below 66 ms on the full lane as well as on route and neutral, so that clock does not separate the lanes. There is no shadcn-admin speed claim.

The `useMemo` in `ApproximateModelFrame` pushes a component id onto `__duiRendered`. AstroPaper's later full-lane samples record 90 pushes for the same 45 roots, so the call count is not one redraw. shadcn-admin's full lane records 29 calls and 25 unique roots while the changed card is `route:/403`. Its route and neutral lanes record 6 calls and 2 unique roots (`ForbiddenError` and the `$error` route component) while the server names 6 screens on route and 16 on neutral. That list is not a redraw oracle and is not the score.

Before renaming the derived comparison flag, the transferred summary SHA-256 values were AstroPaper `20c99f3b4b3a010d76cf8efd9a9422af15185cea86cde2d4791e8330d83baeb2`, shadcn-admin `b58eb325901aa977107b255b1d83a1201d7cd1a7aea9b4cd30d228d9eb1cb6ee`, and shadcn-store `3447d931b14da448bbf0df3dbb04ad2382d7121da3e39dfdf5be065675971ba7`. The per-lane results, configs, and end-of-lane screens are under [evidence](evidence/). Map directories and the Astro baseline state file stayed on the host.


## Four-workload interpretation

Together with [dui-site](../invalidation-paired/README.md), these runs cover 80 edit/viewport pairs and 240 observed saves. Across 80 saves per lane, the visible marker reached its target within 66 ms on 12 full, 14 route and 15 neutral saves. Ten of each lane’s threshold hits came from shadcn-admin at 390, where every fresh-model comparison failed. Requiring a visible marker, a matching model and the threshold leaves 2, 4 and 5 hits respectively. All five neutral hits occurred on dui-site at 390, where route and neutral invoked the same home card.

The derived comparison flag covers marker visibility, model agreement under the recorded oracle, and agreement on changed-card IDs. Renderer-call correctness needs an independent mapping from mounted cards to renderer roots. These measurements do not establish a speed benefit attributable to neutral facts.
