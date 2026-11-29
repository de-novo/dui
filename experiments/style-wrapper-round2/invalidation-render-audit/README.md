# Post-hoc redraw audit

Identity pairing of the four committed invalidation workloads: dui-site text, AstroPaper, shadcn-admin, and shadcn-store. That is 80 edit/viewport identities and 160 selective comparisons (route and neutral, each against the full lane of the same workload, width, edit id, and index). The audit reads the committed result files. It does not run a new timing cohort.

[Report](evidence/report.json) · [Script](audit.py) · [Tests](audit_test.py)

The checklist item for independent redraw validation stays open. Actual renderer claims are 0/160. Memo-evaluation claims are 84/160 on this run. Clock counts below are a separate record.

## What the samples contain

`renders` is the list pushed from `useMemo` in `ApproximateModelFrame`, before `renderer.render`. The recorder is the overlay in [invalidation-paired/overlay.py](../invalidation-paired/overlay.py). The samples have no second list of `renderer.render` calls. A memo comparison that matches a frozen map still leaves the actual-renderer claim withheld (`no-actual-call-instrumentation`).

Each `pairs[]` row stores both an `id` and a `route`. Both strings are indexed to that row's `component` exactly as written. The audit does not prefix `route:` onto a path. Two strings on the same row are aliases of one component, so indexing both is not a collision. A collision is an identifier claimed by two rows, or two rows whose component is shared by the cards actually mounted on that sample. A shared component that the sample does not mount is not a duplicate root.

The full lane is an independent control only when its memo list is exactly one evaluation of each mounted pair's component, the model agrees, and the archive check below passes. Duplicate, missing, or extra evaluations, model disagreement, and an unproven full control withhold the memo claim.

## Archive provenance

AstroPaper, shadcn-admin, and shadcn-store carry `archiveShaAgrees: true` with `archiveSha256` equal to `baseFileSha256` on all three result documents. The map joins on that SHA. Where the map has `strippedCanonicalHash`, it must equal `baseModelHash`. Admin's no-strip `canonicalHash` is a different digest and is not the join key for those three.

dui-site's result files have no `archiveSha256` and no `archiveShaAgrees`. The archive is pinned independently in [invalidation-inputs/manifest.json](../invalidation-inputs/manifest.json). The warm map joins only when all of these hold:

- `fileSha256` equals `archiveSha256` and equals that manifest pin. The workload name is not a key.
- `identicalCopies` is true.
- Map `bytes`, the manifest `archiveBytes`, and `baseModelBytes` on all three result documents are the same integer.
- `hashKind` is `paired-canonical-no-strip`, `canonicalAgrees` is true, and `canonicalHash` equals `baseModelHash` on all three result documents.

A result that sets `archiveShaAgrees` to false stays unverified. A stripped hash is not a substitute for the no-strip hash on this path.

| Workload | Archive SHA-256 | Bytes | Provenance |
|---|---|---:|---|
| dui-site | `a34ba41038ff459f0c8ddbe68e48b938c9f456898bb43ec9daf626bb416e5b16` | 4,246,536 | manifest file SHA, no-strip canonical hash |
| AstroPaper | `714e13842cacb8b25fe7b2a5a55c8274ce6047e10c70ee1cac0663f84dae55bc` | 15,642,613 | `archiveShaAgrees` |
| shadcn-admin | `01ec99c98adb98d279a0d837b9105e5f9a75ca2359c5fb3c415591da32063fbd` | 3,771,971 | `archiveShaAgrees` |
| shadcn-store | `c808f2435d4162e36e873f152f2bfae33b906a8e3e8c4fd7d76df299e781281a` | 7,581,348 | `archiveShaAgrees` |

## This run

Memo claims are allowed for every dui-site comparison (40) and every shadcn-store comparison (40). AstroPaper allows the two cold identities, route and neutral (4). The other 36 Astro comparisons repeat memo ids. shadcn-admin allows none: every mounted population includes the five `/errors/*` rows that share `src/routes/_authenticated/errors/$error.tsx#RouteComponent`, the fresh model disagrees, and the memo list repeats that component.

dui-site at 1440 mounts path strings such as `/`. dui-site at 390 mounts the stored ids such as `route:/`. AstroPaper, shadcn-admin, and shadcn-store mount the stored ids. Both fields are required. Expected roots on the allowed comparisons are `index.html#document`, `astro:/`, and `next-app-router:/users#route`.

| Reason | Comparisons |
|---|---:|
| unproven full control | 76 |
| duplicate memo evaluations | 76 |
| duplicate root | 40 |
| model disagreement | 40 |
| extra memo evaluations | 36 |

Primary reason is duplicate root for all 40 admin comparisons and duplicate memo evaluations for the 36 warm Astro comparisons. The 84 allowed comparisons have no withhold reason. A comparison can carry more than one reason. Those counts are claim gates. They are not timings.

| Workload | Full memo pattern | With this map |
|---|---|---|
| dui-site | 20 samples, 5 evaluations, 5 unique, 5 mounted | Verified by the manifest pin. 1440 matches `route`, 390 matches `id`. Memo claim allowed on all 40 |
| AstroPaper | 2 samples at 45/45/45, 18 samples at 90/45/45 | Joined on `archiveShaAgrees`. The two cold identities match. The 18 doubled samples repeat memo ids |
| shadcn-admin | 20 samples, 29 evaluations, 25 unique, 29 mounted | Joined. The mounted population contains the shared error component. Model disagreement on every sample |
| shadcn-store | 20 samples, 32 evaluations, 32 unique, 32 mounted | Joined. Model agreement is true, memo ids are unique, and all 40 comparisons match |

## Clocks

Cold is index 1. Warm median and nearest-rank p95 use the other measured samples and omit null durations. Every sample in this cohort has a duration, so each width has 1 cold and 9 warm values. `≤66` counts measured attempts. These figures do not decide a redraw claim.

| Lane | Cold ≤66 | Warm ≤66 | All ≤66 | Warm median ms | Warm p95 ms |
|---|---:|---:|---:|---:|---:|
| Full | 1/8 | 11/72 | 12/80 | 163.872 | 1129.406 |
| Route | 1/8 | 13/72 | 14/80 | 132.422 | 1044.597 |
| Neutral | 1/8 | 14/72 | 15/80 | 147.097 | 1065.897 |

The cold hit on every lane is shadcn-admin at 390. The other threshold hits are the remaining nine shadcn-admin 390 saves on each lane, plus dui-site 390 warm saves: 2 full, 4 route, and 5 neutral. Per-width cold values and warm medians are under `clocks.byWorkload` in the report. Pooled warm medians mix the four workloads and are not a workload result.

## Map file

This run used the supplied file and the independent pin:

```
python3 audit.py --mapping ../invalidation-paired/evidence/style-cohort-warm/route-component-map.json --manifest ../invalidation-inputs/manifest.json --out evidence/report.json
```

That file is a `frozen-route-component-map`. `workloads[].pairs` holds the `{id, route, component}` rows. `id` and `route` are both keys. A screen `name`, a workload id, or a parallel `cards`/`renderers` array is not a mapping.

The same script also accepts an `archive-screen-map` whose `maps[].screens` use the same fields. `bytes`, when present, must equal `baseModelBytes`. One entry per archive SHA. An identifier owned by two rows rejects the entry. Extra screen fields other than `id` are ignored. A directory path is rejected rather than searched. An absent file still writes the report, with mapping status `absent`.

## Validation

`python3 -m unittest audit_test.py` passed 10 tests on Boat `bx_b2433yv3` (`dui-render-forms`, small, Python 3.12.3) at 2026-11-29T21:13:32Z, command `cmd_vcxouudjay5a`, exit 0. The check includes the 80 committed identities against the supplied map and the manifest pin. The VM was resumed with `--no-env` and `--ttl 1800` at 2026-11-29T21:12:33Z and reached ready with inbound `boat-only` and `url` null. Stop `stop_5d865fbe5f7ac612` completed unforced at 2026-11-29T21:13:53.706Z. The snapshot had completed at 2026-11-29T21:13:52.909Z, after the tests and before the stop request. No test was run on the M1. `bx_8n7e9nby` was not resumed.
