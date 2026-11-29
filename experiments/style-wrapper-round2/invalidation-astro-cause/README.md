# Why 18 of 20 AstroPaper full-lane edits ran two memo walks

The historical full lane is [invalidation-workloads/evidence/astro-paper/text/full/result.json](../invalidation-workloads/evidence/astro-paper/text/full/result.json). Twenty samples, ten at each viewport. The two samples with `first: true` push 45 component ids. The other 18 push the same 45 ids twice, in the same order, and that order is `mountedBefore` with the `route:` prefix rewritten to `astro:`. This note reads those files, the route and neutral lanes, and the store and admin full lanes. It does not repeat the edit cohort.

The recorder is the overlay in [invalidation-paired/overlay.py](../invalidation-paired/overlay.py). `useMemo` pushes `componentId` before `renderer.render`. The dependency list is `[renderer, laneKey, componentId, width, height, colorScheme, assetUrl, input]`. `invalidationRenderKey` returns the model object when the patch lane is `full`. On `route` and `neutral` it returns a new object for each id in `affectedComponents` and a stable object for every other root. `applyModelPatch` returns a new model, and the overlay calls `rememberInvalidation` on that object. A later render with the same key does not run the callback again, so two pushes are two key changes.

The product sources are the scratch archive `0234313be1325619abf88a34d38d9b38507963cc` plus that overlay. The served hook is `useSourceModelHotReload.ts` and the server is `crates/dui/src/viewer/hot_reload.rs` at that commit. The binary hash on every Astro result is `4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c`.

## Evidence for overlapping restore and edit patches

Each warm full-lane sample stored one wire document: `kind` `patch`, `lane` `full`, 45 affected components, revision `3, 5, … 19` at 1440 and `23, 25, … 39` at 390. The cold samples stored revision 1 and revision 21, each with one walk. Consecutive stored revisions differ by 2 on all 19 steps. Store and admin full lanes use the same step, the same `kind: patch`, and one pass (store 32 calls, admin 29 calls). Their warm `extractMs` values stay under the runner's 150 ms pause. Astro's warm `extractMs` on all three lanes stays above it (full lane 200.871–263.005).

The runner in [invalidation-workloads/run.mjs](../invalidation-workloads/run.mjs) clears `__duiRendered`, writes the marker, waits until that marker is visible, then stores the last `kind === "patch"` wire document. After that store it writes the original source bytes back and sleeps 150 ms. The watcher publishes one model revision per model change and skips a scan whose model did not change (`hot_reload.rs` around the `if !model_changed` continue, then `state.revision += 1`). The restore is the only source write between two stored patches, and it changes the heading, so it is the even revision.

A caught-up client receives `kind: "patch"` when `patch.baseRevision` equals the revision it already applied (`hot_reload.rs`, `stale_client`). One response calls `applyModelPatch` at most once and then `setState` once (`useSourceModelHotReload.ts` lines 59–75). One full-lane patch therefore walks each mounted root once. The two sequential walks are consistent with a restore response followed by the edit response after the counter reset. Only the odd edit revision was retained. The earlier response and its arrival time are inferred. The cold sample of each page has no restore in flight. The 390 cold sample is still one walk at revision 21, after the 1440 page has already published twenty revisions.

Route and neutral warm samples push `["astro:/", "astro:/"]` and their stored patch lists that single affected component. The same pages mount 45 roots. A change to `width`, `height`, `colorScheme`, `assetUrl`, `input`, or `renderer` is shared by every mounted hook, so it would walk all 45. Those lanes walk one root, twice. That is the route-lane token, minted once per patch.

## What a snapshot would have done

The server sends `kind: "snapshot"` when the client has no revision or when `patch.baseRevision` is not the client's revision. The hook then decodes the model. It calls `applyModelPatch` only when that snapshot also carries both `patch` and `graphPatch`. Otherwise it replaces the model and does not call `rememberInvalidation`. The lane key stays the stable per-root token, and the memo callback does not run. A snapshot that does carry both patches still applies once, which is one walk. Neither shape produces the two stored walks. The recorder selected only the last patch, so the saved wire field cannot establish whether another response was a snapshot.

One coalesced snapshot is also how the client would observe the restore and the edit if both were published before a single poll: `baseRevision` would be the restore, the client's revision would still be the previous edit, and the response would be a snapshot. The two-patch account predicts a poll between those publishes.

## Check

[cause.py](cause.py) reads the six historical result files. [cause_test.py](cause_test.py) checks the walk counts, the revision step, the single affected root on the selective lanes, and the pinned branch text. A replay of the lane key counts callback runs for two patch responses, for a route pair, for a decoded snapshot, and for a snapshot that still has a patch.

A live falsifier, not run here, is one warm Astro edit that keeps every wire document from the counter reset until the render snapshot. The account above predicts two `kind: "patch"` documents, revisions `n` and `n + 1`, with `baseRevision` chaining, and a render list of two sequential copies of the 45 roots. A `kind: "snapshot"` in that window, or one patch beside two walks, rejects the account.

## Verification

`python3 cause_test.py -v` passed 8 tests on Boat `bx_b2433yv3` (`dui-render-forms`, small, Python 3.12.3) at 2026-11-29T21:48:43Z, command `cmd_zyodgbxfbssi`, exit 0. The VM had no checkout on its snapshot, so the run used a copy of the six historical result files, the overlay, the runner, and the git objects for `0234313be1325619abf88a34d38d9b38507963cc`. The copy's sha256 was `d77ce5bcd8a8fc99d909e544e77de531ea74de68271396117a53d685553fc2c5`. Resume was `--no-env --ttl 1800` at 2026-11-29T21:47:21Z. Ready state had inbound `boat-only` and `url` null. Stop `stop_7e71dee8c2a0da6b` completed unforced at 2026-11-29T21:48:54.520Z. The snapshot had completed at 2026-11-29T21:48:54.456Z. `bx_8n7e9nby` was not resumed.
