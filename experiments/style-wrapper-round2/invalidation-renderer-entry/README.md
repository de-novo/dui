# Renderer-entry redraw measurement

Scratch measurement of actual `renderDom` invocations on the four pinned invalidation workloads. The recorder wraps the concrete model renderer at entry, return, and error, and keeps the mounted card instance (`screen.id`) beside the component id. Comparison uses the full lane's changed card ids. `acceptanceThreshold` is null. Exact set equality is the agreement rule.

[Comparison](evidence/comparison.json) · [Host](evidence/HOST.md)

The earlier memo figure, 84 of 160, is an independent measurement from `invalidation-render-audit`. The comparison labels it `notThisRun`. This run's agreement is 119 of 160.

## Cohort

80 edit/viewport identities: dui-site, AstroPaper, shadcn-admin, and shadcn-store, each at 1440 and 390, edits 1 through 10. Each identity has a route comparison and a neutral comparison against that identity's full-lane changed cards. That is 160 comparisons. All 160 completed. `rowsWithMissingEvidence` is 0. Renderer error records are 0. Lane failures were empty.

The scratch binary is `e99f2134b802270d2aec069b55cabb53c6900f0e108934f8e306df3baefe8fd0`. Workload samples record that hash and `binaryAgrees: false` against the historical overlay binary `4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c`, which is still the binary at `/home/user/h3-invalidation-paired/target/release/dui`. dui-site's paired result files omit the hash field. Their configs name the scratch binary. Chrome is 151.0.7922.108.

Full `result.json` files stay on `bx_8n7e9nby` under `/home/user/h3-renderer-entry/evidence/`.

## Agreement

| Workload | Route | Neutral | Selective returns |
|---|---:|---:|---|
| dui-site | 19/20 | 20/20 | Changed card `route:/`. One route save at 1440, index 2, also returns four stale pages and returns `route:/` twice |
| AstroPaper | 20/20 | 20/20 | Changed card `route:/`. Index 1 returns it once. Indexes 2–10 return that same instance twice |
| shadcn-admin | 0/20 | 0/20 | Changed card `route:/403`, plus five stale instances that share one component |
| shadcn-store | 20/20 | 20/20 | Changed card `route:/users`, once |

Distinct card sets agree on 59 route and 60 neutral comparisons. Requiring one return per expected card, no extra returns and a matching model reduces these counts to 41 and 42 respectively (83/160). The 36 AstroPaper warm comparisons account for the difference. In this report a stale instance denotes a return for an unchanged card. It does not establish that the user saw outdated content.

The dui-site miss returns `route:/architecture.html`, `route:/cli.html`, `route:/examples.html`, and `route:/examples.html#overlay:manifest-dialog`. Those four are stale. `modelAgrees` is true on that row. The full lane for dui-site returns all five mounted instances on every save, four of them stale, and the changed card is `route:/`.

Every shadcn-admin row has `modelAgrees: false` (`freshModelMismatch` 40). The extra instances are `route:/errors/forbidden`, `route:/errors/internal-server-error`, `route:/errors/maintenance-error`, `route:/errors/not-found`, and `route:/errors/unauthorized`. They share `src/routes/_authenticated/errors/$error.tsx#RouteComponent` and are stale. The changed card `route:/403` is also returned. The full lane returns 29 instances on every admin save, 28 of them stale.

AstroPaper's full lane returns 45 instances. Index 1 returns each once (45 returns, 44 stale). Indexes 2–10 return each twice (90 returns, 44 stale instances). The selective lanes return only `route:/`.

shadcn-store's full lane returns 32 instances, 31 stale, changed card `route:/users`. The 390 full-lane save at index 2 returns those 32 instances twice (64 returns). The other 19 full-lane saves return them once. The selective lanes return `route:/users` once.

`rowsWithRepeats` is 37: AstroPaper indexes 2–10 on both lanes (36) and the one dui-site route miss. `rowsWithSharedComponents` is 40, all shadcn-admin. `rowsWithStaleOutput` is 41: the 40 admin rows and that dui-site row. `rowsWithErrors` is 0.

## Smoke

Before the 80 identities, one AstroPaper full-lane save at 1440 and one at 390 passed the invocation check. Each returned 45 instances. The changed card was `route:/`. The other 44 returns were stale. Those two saves are outside the 160 comparisons.

## Boundary

The first scratch link embedded the paired checkout's canvas, because the copied build script had that checkout path baked in. The binary then lacked `__duiRendererInvocations`. A content stamp in this checkout's `build.rs` forced the script to compile against `/home/user/h3-renderer-entry/checkout`. The linked binary above contains the wrapper. Donor `/home/user/dui` stayed `cde937da2b68b1daffec3ec8e834ea3d30c98aef` with porcelain hash `90fa2d76cb34294aef789a4f5eae4f112521ecc5de2ec9092428df79fdf8a338`. AstroPaper donor stayed `217c4e3362aa481951a6e1cc8ebde4a468f1074c` with an empty porcelain. The four edit needles were present after the run.
