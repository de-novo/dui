# AstroPaper restore timing, one full lane at 1440

The historical full lane stored one wire document per edit. Eighteen of twenty samples walked the same 45 roots twice, and the stored revisions step by 2. [invalidation-astro-cause/README.md](../invalidation-astro-cause/README.md) accounts for that as a restore patch landing inside the next edit window: the runner sleeps 150 ms, and the warm Astro extract sits above that pause. This run kept every client response from the counter reset through the render snapshot, on the same pinned tree and the same renderer binary, and compared that pause with a wait for the restored model and a visible restored heading.

The raw file is [evidence/result.json](evidence/result.json) (134944 bytes, sha256 `083fa4c2426d5f492840b95f5915e166c77574b3723da4b184dbe30926f9f23e`). Its `verdict.label` is `mixed` (`pauseHit` 6/6, `waitHit` 0/6). That label is the scorer in [summarize.mjs](summarize.mjs) as it ran. The rows themselves separate the two arms. `result.json` was left as written.

## Frozen inputs

| Input | Value |
| --- | --- |
| Host | `bx_8n7e9nby` (`dui-render-web`), resume `2026-11-29T22:15:17Z`, `--no-env`, TTL 1800, `nextStartDollars` 0, included hours remaining 296.07, start counts before resume 0/3/12 |
| AstroPaper | `217c4e3362aa481951a6e1cc8ebde4a468f1074c`, porcelain empty |
| `src/pages/index.astro` | sha256 `10969fe783dc7da10d561e489ec759b766d3b60986d86dec948df05cb04fdc57` before and after, on the donor, the workloads fixture, and the restored scratch |
| Renderer | `/home/user/h3-invalidation-paired/target/release/dui`, sha256 `4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c` |
| Archive hash, retained | `714e13842cacb8b25fe7b2a5a55c8274ce6047e10c70ee1cac0663f84dae55bc`, 15642613 bytes. Not recomputed here |
| Lane / viewport | `DUI_INVALIDATION_LANE=full`, `DUI_HOT_TIMING=1`, 1440×920, device scale 1 |
| Edits | 7 per arm (1 cold + 6 warm), marker `Trace 1440 NN`, needle `Mingalaba`, screen `route:/` |
| Serve | `http://127.0.0.1:44857`. Chrome 151.0.7922.108. Node v24.22.1 |
| Scratch | `/home/user/h3-astro-restore-control/fixture`, tar of the clean donor `/home/user/astro-paper` with `node_modules` left behind. The workloads fixture has no `.git`, so it was not the pick |

The donor `/home/user/astro-paper`, the workloads fixture, and `/home/user/dui` were not written. [evidence/source-sha.txt](evidence/source-sha.txt) (sha256 `26ac8407b2959a5f09ca09a3da7f322b014c00a0e34b13dad06133512b433bc9`) records the four index hashes: pick before/after, donor before/after, workloads fixture before/after, and the scratch after restore. `pins.binaryAgrees` and `pins.revisionAgrees` are true. `failure` is null. `restored` is true. The 28 server `hot-edit` lines pair with the 14 edits and 14 restores. Every one names `changedFiles: ["src/pages/index.astro"]`, `parsedFiles` 53, `reusedFiles` 0.

Prior timings are copied into `priorTimings` and were not recomputed. Full lane at 1440: median 974.793 ms, p95 1199.383 ms, 0/10 at or below 66 ms. Full lane at 390: median 400.969 ms, p95 455.220 ms, 0/10 at or below 66 ms. Historical warm full-lane `extractMs` 200.871–263.005. Twenty samples, 2 single walks (the cold firsts), 18 double walks. Stored wire revisions on that lane are the odd numbers and step by 2.

## What was compared

Both arms use a fresh page on the same server. Each sample clears the render list, writes the marker, and keeps every response until the heading is visible. The window render list is the card ids pushed onto `__duiRendered` by the time of the second animation frame after that heading. `applyQueuedAt` is the moment `Response.json` resolves the source-model poll. `applyReturnedAt` is a microtask queued after that resolve, so it includes the poll turn until its next await. It is not a timestamp inside `applyModelPatch`. On this run the span is 8 ms for the cold pause patch and 0 or 1 ms for every other window or gap patch.

`pause-150` then sleeps 150 ms. `wait-restored` polls until a patch or snapshot parsed at or after the restore write has applied and the selected card shows `Mingalaba` again. Responses seen while arming the next edit are stored on the sample that wrote the restore, as `gapResponses`. Sample N's gap is the restore after sample N. It is the document in front of sample N+1. A 30 ms slack (`restoreWriteAt - 30`) is used only as the start of that filter. After the seventh edit, a tail snapshot fills the last gap, then the page waits until that restore is applied. The drain is outside the recorded windows. `drained` is true on both arms.

## Pause arm

Startup on the first page: a `kind: snapshot` at revision 0 (`hasModel`, no patch, watch `starting`), then `kind: unchanged` at revision 0 with watch `ready`.

The cold sample is one `kind: patch`, revision 1, `baseRevision` 0, `statusRevision` 2, lane `full`, `affectedCount` 45, 45 card returns, heading `Trace 1440 01`. Its 150 ms gap is empty.

All 6 warm windows contain exactly two `kind: patch` documents, zero snapshots, `baseRevision` chaining (`n` then `n+1`), lane `full`, `affectedCount` 45 on both, and 90 card returns (two sequential copies of the same 45 ids). Both documents have `parsedAt` at or after `armedAt` and at or after the previous restore write. The 150 ms gap on every sample is empty. `statusRevision` is `revision + 1` on every patch.

| Sample | Revisions (base) | Renders | Edit extract ms | Restore extract ms | First patch after arm / after previous restore write |
| --- | --- | --- | --- | --- | --- |
| 2 | 2 (1), 3 (2) | 90 | 335.252 | 263.800 | 224 ms / 377 ms |
| 3 | 4 (3), 5 (4) | 90 | 266.941 | 330.070 | 151 ms / 304 ms |
| 4 | 6 (5), 7 (6) | 90 | 369.778 | 248.948 | 219 ms / 372 ms |
| 5 | 8 (7), 9 (8) | 90 | 266.580 | 259.678 | 134 ms / 287 ms |
| 6 | 10 (9), 11 (10) | 90 | 275.852 | 256.813 | 140 ms / 293 ms |
| 7 | 12 (11), 13 (12) | 90 | 297.541 | 257.480 | 146 ms / 299 ms |

`armedAt` is 153 ms after the previous restore write on each of those six samples. No warm gap contains the restore. The seventh restore is not in sample 7's tail either. The next page's first document is a snapshot of revision 14, `baseRevision` 13, `affectedCount` 45, `hasModel`, `hasPatch`, and `hasGraphPatch`, watch `ready`. That snapshot is the startup record, outside every edit window. The pause page's drain responses were not copied into the sample.

## Wait arm

The cold window is one patch, revision 15, `baseRevision` 14, 45 card returns, heading `Trace 1440 01`, `gateVisible` true. Its gap is patch revision 16 with 45 card returns. `gapWaitMs` is 831.

All 6 warm windows contain exactly one `kind: patch`, zero snapshots, 45 card returns, lane `full`, `affectedCount` 45, and `gateVisible` true. Each window's `baseRevision` equals the previous sample's gap revision, and that gap patch's `applyReturnedAt` is before `armedAt`. Each recorded gap is one patch and one 45-id walk.

| Sample | Window revision (base) | Previous gap revision | Armed after that gap's applyReturnedAt | Edit extract ms | Restore extract ms | gapWaitMs |
| --- | --- | --- | --- | --- | --- | --- |
| 2 | 17 (16) | 16 | 494 ms | 323.892 | 288.783 | 509 |
| 3 | 19 (18) | 18 | 190 ms | 339.578 | 239.810 | 446 |
| 4 | 21 (20) | 20 | 171 ms | 317.297 | 294.091 | 698 |
| 5 | 23 (22) | 22 | 367 ms | 272.227 | 244.289 | 456 |
| 6 | 25 (24) | 24 | 172 ms | 300.433 | 270.798 | 489 |
| 7 | 27 (26) | 26 | 177 ms | 301.081 | 280.898 | 496 |

No edit window on either arm contains a snapshot. `pauseOnePatchTwoWalks` is false. `waitStillDouble` is 0. `notes` is empty. Client kinds in the file are `snapshot`, `unchanged`, and `patch`.

## How to read `verdict.label`

`judge` marks a warm wait row as a hit only when the gap stored on that same row feeds that row's window: one gap patch, `baseRevision` equal to the gap revision, and `applyReturnedAt` before `armedAt`. The probe stores the restore on the sample that wrote it, so the gap revision is `window.revision + 1` and `feeds` is false on every wait row. `waitHit` is 0, `pauseHit` is 6, and the label is `mixed`. Re-running `judge` on this file produces that label again.

The cross-sample reading is the one the arms were built to produce. Every pause warm window holds the late restore patch and the edit patch, with an empty 150 ms gap and two 45-root walks. Every wait warm window holds one patch and one walk, and the restore that feeds it was applied, with its 45 card returns, before the next arm. That matches the account in the cause note for this lane, this width, and these six warm samples per arm. It does not replace the stored label.

## This run's extract band

Server `extractionMs` across all 28 hot edits is 239.810–369.778. Every value is above 150. The historical warm full-lane band 200.871–263.005 stays the cited prior. This host was slower, and the pause still expired before the restore document was parsed.

## Limitations

- One width and the full lane only. Six warm samples per arm, not the historical 18. The 390 lane and the route and neutral lanes were not rerun.
- `applyReturnedAt` includes the poll turn until the next await. The 30 ms slack applies only to the gap filter.
- The post-arm drain is outside the sample windows, and the pause page's drain responses are not in the file. The revision counter continues across arms; each arm has a fresh page, and the second page's first response is a snapshot because that client had no revision.
- There is no fresh-model hash oracle, and this file does not replace the cohort timings.
- The scratch copy omitted `node_modules`. The first `drive.sh` attempt exited before any edit because Node ESM ignored `NODE_PATH` for `playwright-core`. The recorded run resolved Playwright through a symlink to `/home/user/phase/node_modules` and exited 0.
- No product source was edited and nothing was committed. The serve URL stayed on `127.0.0.1`. No other VM was used.

## Host stop

Stop `stop_f3a36f7452d9a184` was requested unforced at `2026-11-29T22:20:16.108Z`. `boat info` then reported `state` `stopped`, `stop.forced` false, `stop.status` `completed`, `stop.endedAt` `2026-11-29T22:20:17.744Z`, `stoppedAt` `2026-11-29T22:20:17.708Z`, `lastSnapshotStatus` `completed`, `snapshotVerifiedAt` `2026-11-29T22:20:20.441Z`, `url` null, inbound `boat-only`. The result file was already local and hash-matched before that stop. The stop is logged in `~/.t3/handoff/boat-starts.log` as not a start.
