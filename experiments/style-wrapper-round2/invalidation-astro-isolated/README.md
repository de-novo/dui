# AstroPaper policies after a confirmed restore

The full-lane restore control kept one edit patch and one 45-id walk when the previous restore had reached the model and the screen. Route, neutral, and the 390 width were still open. This run applies that same gate to full, route, and neutral, at 1440 and 390, on one binary.

[Result](evidence/result.json) SHA-256 `5102909eda5fa3f3f9305d0d39e3373cfc52784e2afabe2f47265dab0e1c1b99` (632,546 bytes). [Host](evidence/host.json). `speedClaim` is null. The cited cohort timings in `priorTimings` are copied and were not recomputed.

## Frozen inputs

| Input | Value |
| --- | --- |
| Host | `bx_8n7e9nby` (`dui-render-web`), resume `2026-11-29T23:02:00Z`, `--no-env`, TTL 1800, `nextStartDollars` 0, included hours remaining 295.93, start counts before resume 0/6/17 |
| AstroPaper | `217c4e3362aa481951a6e1cc8ebde4a468f1074c`, porcelain empty |
| `src/pages/index.astro` | sha256 `10969fe783dc7da10d561e489ec759b766d3b60986d86dec948df05cb04fdc57` before and after, on the donor, the workloads fixture, and the restored scratch |
| Renderer | `/home/user/h3-renderer-entry/target/release/dui`, sha256 `e99f2134b802270d2aec069b55cabb53c6900f0e108934f8e306df3baefe8fd0`. The same hash is on every arm, before and after. It matches the renderer-entry build and contains `__duiRendererInvocations` and `DUI_INVALIDATION_LANE` |
| Overlay | `/home/user/h3-invalidation-paired/experiment/overlay.py` sha256 `0c400089b51cd8ac912a1393859c87b05d0e6a749d4ccec053d91738bc59e7ff`, unchanged. Checkout `hot_reload.rs` sha256 `068fd19c80c03d6b9eab896db777e34e403b5c0e88c4084298155ca7cd44e6df`, contains `select_invalidation`, unchanged |
| Model file | each lane's mapped `source-model.json` sha256 `714e13842cacb8b25fe7b2a5a55c8274ce6047e10c70ee1cac0663f84dae55bc` |
| Oracle | `astro-model.mjs` from that renderer-entry target, sha256 `e4f1ddd944c97969a7b615510e9f6e0efa97a0269866372a9c50844b9903ef31`, with the clean baseline state |
| Schedule | 7 edits per page, marker `Trace {width} NN`, needle `Mingalaba`, file `src/pages/index.astro`, screen `route:/`. Widths 1440×920 then 390×844. Lanes full, then route, then neutral. One server per lane |
| Clock / gate | two animation frames after the marker is visible. The next edit is armed only after a patch or snapshot parsed at or after the restore write has `applyReturnedAt` and the heading shows `Mingalaba` |
| Serve | `http://127.0.0.1` ports 35141, 37155, and 36635. Chrome 151.0.7922.108. Node v24.22.1 |
| Scratch | `/home/user/h3-astro-isolated/fixture`, tar of `/home/user/astro-paper` with `node_modules` left behind |

Every page records that binary hash and those two overlay hashes. `verdict.sameBinary` and `verdict.sameOverlay` are true. The historical overlay binary `4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c` was not the process. That binary has no instance recorder.

[evidence/source-sha.txt](evidence/source-sha.txt) is sha256 `26ac8407b2959a5f09ca09a3da7f322b014c00a0e34b13dad06133512b433bc9`. Donor, workloads fixture, and scratch index bytes match the pin. `failure` is null. `restored` is true.

## What was recorded

Each page is fresh. Sample 1 is cold: nothing is restored before it. Samples 2–7 are warm. The restore that follows sample N is stored on sample N, and sample N+1 is armed only after that restore is confirmed. The window revision, its `baseRevision`, and the previous gap revision are kept. A warm chain counts when the gate was confirmed, `armedAt` is after that restore's `applyReturnedAt`, the window `baseRevision` equals the gap revision, and the window revision is the next integer.

Direct calls are `renderDom` returns keyed by mounted instance (`route:/` for the home card, component id `astro:/`). The overlay walk is the `__duiRendered` id list, scored as one sequential walk when the calls are one copy of the unique ids. The fresh oracle hashes `astro-model.mjs` against the watcher snapshot while the marker is still in the file. Empty arrays, empty objects, and nulls are removed and keys are sorted before the hash.

`node --test score.test.mjs` passed 7 tests locally before the run. That check uses no browser and writes no timings.

## Cold samples

Six cold samples, one per page. All six have a visible marker, the two-frame clock, one `kind: patch`, zero snapshots, one overlay walk, a fresh-oracle match, and direct returns with no errors. A cold sample has no previous restore, so `chain` is 0. That is the cold shape, not a missing predecessor.

| Page | Window revision (base) | Lane / affected | Overlay | Direct returns |
| --- | --- | --- | --- | --- |
| full 1440 | 1 (0) | full / 45 | 45 once | 45 instances, `route:/` once, 44 stale |
| full 390 | 15 (14) | full / 45 | 45 once | 45 instances, `route:/` once, 44 stale |
| route 1440 | 1 (0) | route / 1 | `astro:/` once | `route:/` once, stale 0 |
| route 390 | 15 (14) | route / 1 | `astro:/` once | `route:/` once, stale 0 |
| neutral 1440 | 1 (0) | neutral / 1 | `astro:/` once | `route:/` once, stale 0 |
| neutral 390 | 15 (14) | neutral / 1 | `astro:/` once | `route:/` once, stale 0 |

`statusRevision` is `revision + 1` on every edit patch. The first page of each lane starts with a revision-0 snapshot (`watch: starting`) and a revision-0 unchanged (`watch: ready`). The 390 page starts with one snapshot at revision 14, `watch: ready`, carrying the lane's affected set.

## Warm samples

Thirty-six warm samples. All 36 have the previous restore confirmed in the model and the DOM before arming, one patch, zero snapshots, an adjacent revision, one overlay walk, a fresh-oracle match, a visible marker, and the two-frame clock. `verdict.missing` is empty. No arm failed.

Full warm windows affect 45 components and return 45 instances once each. `route:/` is returned once and is not stale. The other 44 returns are stale: the output stamp matches the previous return for that instance and the model stamp does not. Route and neutral warm windows affect 1 component, push `astro:/` once, and return only `route:/` once, with no stale return.

The restore gap on every sample, including the last sample of a page, is one patch at the next revision. Full gaps walk 45 instances once. Route and neutral gaps return `route:/` once. Those gap calls are outside the edit window.

| Page | Warm revisions (base) | Previous gap | Direct returns per warm edit |
| --- | --- | --- | --- |
| full 1440 | 3 (2), 5 (4), 7 (6), 9 (8), 11 (10), 13 (12) | 2, 4, 6, 8, 10, 12 | 45 once, home once |
| full 390 | 17 (16) through 27 (26), step 2 | 16 through 26 | 45 once, home once |
| route 1440 | 3 (2) through 13 (12), step 2 | 2 through 12 | `route:/` once |
| route 390 | 17 (16) through 27 (26), step 2 | 16 through 26 | `route:/` once |
| neutral 1440 | 3 (2) through 13 (12), step 2 | 2 through 12 | `route:/` once |
| neutral 390 | 17 (16) through 27 (26), step 2 | 16 through 26 | `route:/` once |

## Startup, outside the edit windows

The invocation sink is cleared when the heading is first visible, before sample 1 is armed. Those startup returns are not cold or warm samples.

| Page | Startup wire | Returns |
| --- | --- | --- |
| full, route, neutral at 1440 | snapshot 0, then unchanged 0 | 45 instances, each once |
| full 390 | snapshot 14, affected 45, lane full | 45 instances, each twice. `route:/` has one stale return |
| route 390 | snapshot 14, affected 1, lane route | `route:/` twice, one of them stale; the other 44 instances once |
| neutral 390 | snapshot 14, affected 1, lane neutral | same shape as route 390 |

The 390 page attaches to a server that has already published revision 14. Its startup snapshot is that catch-up, before the gated edits.

## Time from the start of the write to the visible marker

The following durations are `visibleAt - editWriteAt` in milliseconds. The runner records wall-clock milliseconds immediately before its synchronous file write. The browser reads the same host clock after the marker passes the visibility check and two animation frames elapse. Each row has one first edit and six repeat edits. The warm p95 is the largest of those six observations (nearest rank).

| Policy | Width | First edit | Warm median | Warm p95 | Within 66 ms |
|---|---:|---:|---:|---:|---:|
| Full | 1440 | 1581 | 821 | 1189 | 0/7 |
| Full | 390 | 406 | 358.5 | 368 | 0/7 |
| Route | 1440 | 392 | 929 | 1476 | 0/7 |
| Route | 390 | 301 | 310 | 328 | 0/7 |
| Neutral | 1440 | 976 | 737.5 | 1263 | 0/7 |
| Neutral | 390 | 316 | 295 | 313 | 0/7 |

The three policies ran in a fixed order on one AstroPaper heading. The experiment establishes which cards returned for that edit. The small sequential samples do not establish a latency ranking.

## This run's extractionMs

Server `extractionMs` on the 42 edits is 228.724–377.914. The 42 restores are 227.299–372.807. Per page, cold is the first value and warm is the range:

| Page | Edit cold / warm | Restore cold / warm |
| --- | --- | --- |
| full 1440 | 362.959 / 284.180–377.914 | 327.318 / 252.739–319.891 |
| full 390 | 258.978 / 229.390–254.196 | 233.518 / 227.299–262.074 |
| route 1440 | 250.738 / 250.557–309.491 | 305.480 / 240.906–298.222 |
| route 390 | 242.576 / 239.048–272.983 | 244.363 / 244.320–255.615 |
| neutral 1440 | 267.756 / 259.448–330.494 | 285.839 / 277.722–372.807 |
| neutral 390 | 251.547 / 228.724–245.004 | 234.744 / 229.926–243.180 |

The historical warm full-lane band 200.871–263.005 stays the cited prior. `speedClaim` is null.

## Limitations

- Six warm samples per page, not the historical ten. The schedule is the same seven edits on every page.
- `applyReturnedAt` includes the poll turn until the next await. The 30 ms slack applies only to the gap filter.
- A stale return means the output stamp matched a previous return for that instance while the model stamp changed. It does not establish that the user saw outdated content.
- The DOM card query counted nested nodes, 449 at 1440 and 45 at 390. The instance list from `renderDom` is the direct count. Those 449 nodes are not 449 renderer calls.
- The second page's startup returns sit outside the gated samples. The edit windows on that page are still one walk.
- The scorer's local tests do not create timings. This file does not replace the cohort timings.
- The verification server listened on `127.0.0.1` on the research VM.

## Host stop

The result and source-sha were local, and their hashes matched the VM, before the stop. Stop `stop_55bf43d1ddd9e73a` was requested unforced at `2026-11-29T23:04:42.269Z`. `boat info` then reported `state` `stopped`, `stop.forced` false, `stop.status` `completed`, `stop.endedAt` `2026-11-29T23:04:42.778Z`, `stoppedAt` `2026-11-29T23:04:42.741Z`, `url` null, inbound `boat-only`.

The snapshot boat reports as latest is `103d27b9-3ca1-4f3c-8175-94789f86a991`, status completed, created `2026-11-29T23:04:19.694Z`, verified `2026-11-29T23:04:22.032Z`, generation 114. Its tree contains `/h3-astro-isolated/evidence/result.json` and `source-sha.txt`. That snapshot was created before the stop request, and the stop did not publish a later snapshot id. The evidence file was already on disk when that snapshot was created. The stop is logged in `~/.t3/handoff/boat-starts.log` as not a start.
