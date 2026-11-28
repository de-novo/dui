# Route-scoped save-to-visible study

The full extraction controls met 66 ms on 0 of 80 saves. The final route-scoped candidates met it on 45 of 80, with 80 visible updates and whole-model agreement on all 80. Each row is ten local text or title edits to one selected route. Elapsed time ends after the changed marker is visible and two animation frames have run. Desktop and mobile used independent mounts. Full and partial variants for an app ran on the same Boat Linux VM. Compare variants within a row.

| App | CSS width | Full median / p95 (ms) | Route-scoped median / p95 (ms) | Full ≤66 | Route-scoped ≤66 |
|---|---:|---:|---:|---:|---:|
| dui.sh | 1440 | 214.5 / 1103.1 | 167.5 / 1099.7 | 0/10 | 0/10 |
| dui.sh | 390 | 127.5 / 150.3 | 87.0 / 139.7 | 0/10 | 1/10 |
| AstroPaper | 1440 | 865.5 / 2033.5 | 348.2 / 2339.4 | 0/10 | 0/10 |
| AstroPaper | 390 | 447.9 / 566.0 | 52.1 / 102.0 | 0/10 | 9/10 |
| shadcn-admin | 1440 | 362.6 / 483.8 | 37.7 / 436.1 | 0/10 | 9/10 |
| shadcn-admin | 390 | 302.6 / 311.3 | 41.1 / 75.2 | 0/10 | 9/10 |
| shadcn-store | 1440 | 1870.0 / 1937.7 | 55.0 / 93.5 | 0/10 | 9/10 |
| shadcn-store | 390 | 1750.2 / 1771.3 | 55.7 / 82.8 | 0/10 | 8/10 |

The Astro/HTML candidate retains the model in memory, replaces route-owned facts, reuses a proven unchanged graph and invalidates the changed card. The TSX candidate verifies a literal edit from syntax trees, updates the owning component and source spans, and notifies subscribed card roots. Unknown edits use the full extraction fallback. The measured fixtures exercise targeted text edits, not the full space of shared components, import changes, route additions or CSS edits. In particular, these figures do not predict arbitrary file-save latency.

The static candidates still missed the desktop deadline on every save. AstroPaper's desktop p95 increased despite its lower median. A failed client optimization preserved archive identity without changing the mobile comparator and lost nine of ten updates in each static app. A correct server-side digest cannot detect that defect. Keep the visible-marker assertion alongside model equality.

The route projection is useful as a transient execution unit. The measurements validate in-memory route updates while the full JSON v1 remains the exchange artifact. A separately persisted shard format, crash recovery and a general dependency index for shared files require their own evidence.

[Static implementation, reproduction and comparison captures](static/README.md) · [TSX implementation, reproduction and comparison captures](tsx/README.md)
