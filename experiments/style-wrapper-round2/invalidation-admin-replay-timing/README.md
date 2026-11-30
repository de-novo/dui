# Replay latency on pinned shadcn-admin /403

Measured 2026-11-29 on `bx_8n7e9nby`. This cohort times the already-built replay binary. The sibling import-replay result stays the model-agreement measurement. Its counts and files were not edited.

The binary is `/home/user/h3-invalidation-import-replay/replay-dui`, sha256 `f540b5cfe109649c6c684f24b2f067a198076c211251379e9e4104fb67415431`. It contains `DUI_INVALIDATION_LANE` and does not contain `__duiRendererInvocations`. The fixture is shadcn-admin `e16c87f213a5ba5e45964e9b67c792105ec74d26`, tar-copied into a scratch directory. `forbidden.tsx` is `5451c13f3f0bcdcbfb70283bde8daa1032670d402263ec1bb884c681702bdd3e`. `tsconfig.json` is `23c57da26bcec4996c4168f01187840c8ec08a1d60c2dd0edad6d984f5c33680`. The donor checkout stayed `cde937da2b68b1daffec3ec8e834ea3d30c98aef`. Stock release, `syntax.rs`, and `hot_reload.rs` stayed at the pins in [evidence/pins-before.txt](evidence/pins-before.txt) and [evidence/pins-after.txt](evidence/pins-after.txt).

The schedule replaces `>Access Forbidden<` in `src/features/errors/forbidden.tsx` with `>Trace {width} NN<` on `route:/403`, then restores the original bytes before the next write. Widths are 1440×920 and 390×844, device scale 1, ten edits each, lanes `full`, then `route`, then `neutral`. One `dui` or browser process ran at a time. The heading on that card is `403`. The phrase `Access Forbidden` is body text. Restore is confirmed only when that phrase is hit-testable, neither the heading nor the card text contains `Trace`, and the watcher canonical hash is back at the base pin.

The clock starts when `writeFileSync` returns and stops at `performance.timeOrigin + performance.now()` inside the second animation frame after the marker range has non-zero geometry and `elementFromPoint` hits the selected card. A fresh `dui model` canonical document, diagnostics included, must match the watcher snapshot. Canonical text drops nulls and empty containers, sorts object keys, and keeps array order. The base pin is `1a208fd2e6c4b660d61c85bb7fbc4796151f6f6bf97025c9d84849e56835ceb4`. The map file pin is `01ec99c98adb98d279a0d837b9105e5f9a75ca2359c5fb3c415591da32063fbd`. `Trace 1440 01` stays on `707a6399749af0b3d77e0a0c57a49dc944b38714e7f2206031b788e3fabb654c`.

`speedClaim` and `crossBuildSpeedup` are null. `memoPushesUsed` is false. Memo pushes are not treated as renderer calls.

## Opt-in verifier

One full-lane 1440 edit, marker `Trace 1440 01`, ran before the text loop. [evidence/verifier/result.json](evidence/verifier/result.json) passed. Fresh and watcher hashes both matched the fresh pin. Diagnostics were 20 and 20, and the four historical unresolved-import records matched. The sample was visible and verified. `totalMs` was 935.56201171875. The clock was not inverted. The changed-card set was `["route:/403"]`. Restore confirmed in 146 ms with the watcher back at the base pin and heading text `403`. This sample is outside the warm percentiles below.

## Text cohort

Every text sample was visible and verified. Missed saves were 0. Unverified saves were 0. Restores were confirmed. Diagnostics were 20/20 with the historical records matching. The same marker produced the same fresh hash on all three lanes, and that hash matched the watcher. `Trace 1440 01` is the fresh pin above. `Trace 390 01` is `c6e6b22340b8f29c05feb66cebb2ac2db1fba35b149c56451853b3c38090dfdf`. Server lanes were `full`, `route`, and `neutral` respectively.

Warm samples are verified edits with index greater than 1. The median is the middle value of nine. Nearest-rank p95 is index `ceil(0.95 * n) - 1`. The ≤66 ms counts below are warm verified samples only. The first edit is separate.

| Lane | Viewport | First ms | Warm n | Median ms | p95 ms | Warm ≤66 | Missed | Unverified |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| full | 1440×920 | 485.75634765625 | 9 | 149.87939453125 | 189.954345703125 | 0 | 0 | 0 |
| full | 390×844 | 59.763671875 | 9 | 65.61083984375 | 75.506103515625 | 5 | 0 | 0 |
| route | 1440×920 | 215.64306640625 | 9 | 145.5615234375 | 168.931396484375 | 0 | 0 | 0 |
| route | 390×844 | 75.69091796875 | 9 | 60.33642578125 | 72.452880859375 | 7 | 0 | 0 |
| neutral | 1440×920 | 459.48486328125 | 9 | 162.895263671875 | 213.740966796875 | 0 | 0 | 0 |
| neutral | 390×844 | 75.320068359375 | 9 | 69.01953125 | 79.404296875 | 3 | 0 | 0 |

The full 390 first edit is also ≤66 ms, so that group has 6 verified samples at or below 66 ms. No 1440 sample was at or below 66 ms.

Raw `totalMs` values, index 1 through 10:

| Lane | Viewport | Milliseconds |
|---|---|---|
| full | 1440 | 485.75634765625, 111.369140625, 189.954345703125, 187.980224609375, 104.082275390625, 162.143798828125, 149.87939453125, 143.603515625, 94.1171875, 175.102783203125 |
| full | 390 | 59.763671875, 63.181396484375, 58.031494140625, 66.62158203125, 60.767822265625, 75.506103515625, 68.83984375, 62.632568359375, 70.3349609375, 65.61083984375 |
| route | 1440 | 215.64306640625, 133.611328125, 139.208740234375, 148.18408203125, 134.7802734375, 168.931396484375, 145.5615234375, 83.81494140625, 166.591796875, 146.580078125 |
| route | 390 | 75.69091796875, 57.917236328125, 61.479736328125, 72.057373046875, 60.33642578125, 64.88720703125, 72.452880859375, 52.572021484375, 52.664306640625, 49.97998046875 |
| neutral | 1440 | 459.48486328125, 168.295654296875, 162.895263671875, 146.54443359375, 202.28662109375, 213.740966796875, 150.12353515625, 131.7333984375, 141.070068359375, 166.385498046875 |
| neutral | 390 | 75.320068359375, 77.8359375, 79.404296875, 69.01953125, 58.685302734375, 58.5498046875, 66.6328125, 77.1796875, 62.940673828125, 73.950927734375 |

The per-sample documents are [evidence/text/full/result.json](evidence/text/full/result.json), [evidence/text/route/result.json](evidence/text/route/result.json), and [evidence/text/neutral/result.json](evidence/text/neutral/result.json). The scorer output is [evidence/text/summary.json](evidence/text/summary.json). Re-scoring those three files locally reproduced that summary.

## Changed cards

All 40 route and neutral comparisons, both viewports and all ten indexes, had instance ids available. Each changed-card set was `["route:/403"]` on both the full arm and the compared arm, so `equal` is true for all 40. `rendererReturnIds` is null on every sample. Renderer-return comparison stays unavailable. The stored `textAfter` value is the first 180 characters of the shadow text and begins with the card CSS, so that snippet does not contain the marker. Screen change is the marker hit-test plus the changed-card instance.

The `marker-*.png` files were taken after the restore write. They show the restored `403` / `Access Forbidden` card. The three 390 screenshots are the same bytes, sha256 `f26075e11009f2dca82ad64b10b391ce7a3b514bfe76fb2c37e0bd3a09458d3a`.

## Reproduction and validation

`sh drive.sh --opt-in` refuses to build. If the pinned binary is missing, it searches only `/home/user/h3-invalidation-import-replay` for the same hash. The recorded command was that opt-in drive, pid 17575, from 2026-11-29T23:53:23.387Z. `drive.log` and `pins-after.txt` were written at 2026-11-29T23:54:30.217Z, and the log ends in `drive-complete`. Chrome was 151.0.7922.108. Node was v24.22.1.

An earlier process in this session timed out after the full-lane 1440 edits because the 390 page required a hit-test of `Access Forbidden` before the selected card was scrolled into view. Those rows were deleted before the recorded run. The recorded probe scrolls the selected card into view, then requires the same hit-test the clock uses. Harness sha256: `drive.sh` `522243c10df38545bc261f4171d1d61fd8e4cb56daf40866cf231d9091287637`, `probe.mjs` `d9fc34f2b9841a3ae8acffe5c6847a3b93cbf062d5803d265191de0f01eb7d9c`, `score.mjs` `6662b5ae9c902775d9739725c405f48c5e899491b059f1b3f22c192ba9c3570c`. `node --test score.test.mjs` passed 7 tests. `node --check` passed for `probe.mjs` and `score.mjs`. `sh -n drive.sh` passed.

The shared fixture porcelain was empty after the drive. Both pinned fixture files and the scratch title matched the hashes above.

## Host

Resume at 2026-11-29T23:40:51Z used `--no-env` and a 1800-second TTL. Before that resume, included hours remaining were 295.74, above the 55.56 floor, `nextStartDollars` was 0, active sandboxes were 0, and the start log counted 2/13/44 against 8/45/150. Ready state had `url` null, `desktopUrl` null, inbound `boat-only`, and `archiveAfter` 2026-11-30T00:10:52.376Z. `boat scp` returned 403 `inbound_closed`. The evidence archive was copied with `boat exec`. Guest hostname was `box-node-86359ace9b2dc9f9`, Linux 6.8.0-117-generic x86_64. Stop `stop_7facb9efe1a9cbb0` completed unforced at 2026-11-29T23:57:04.879Z. Snapshot `0a011134-ba32-429a-800b-0d0eb0eb635b` completed at 2026-11-29T23:57:04.794Z. `boat info` reports that same `snapshotVerifiedAt`. `url` is null. `bx_b2433yv3` was not used. The host record is [evidence/host.json](evidence/host.json).
