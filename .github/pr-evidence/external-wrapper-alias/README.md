# External wrapper alias

A synthetic two-module fixture imports an uninstalled external UI namespace, assigns its member to an immutable local identifier, re-exports that alias through a barrel, and places a heading inside it. The archive identifies the external module and symbol. It can draw the heading written by the caller, while the behavior and markup contributed by the external package remain unknown. A local function component provides the control case.

Boat Linux ran the debug build at `daca9e506544a7ac899632c2a520acdfba4b61ff`. The embedded browser engine displayed the versioned archive. No external component implementation was installed or executed. There is no upstream pixel reference for this synthetic package. Both modes produced one screen.

| Map and viewport | Authored heading | Hook value displayed | Visible saves (6 s deadline) | Median / p95 (ms) |
|---|---|---|---:|---:|
| Bare · 1440×920 | Incoming freight | [status] | 10/10 | 66.8 / 99.2 |
| Bare · 390×844 | Incoming freight | [status] | 10/10 | 65.5 / 78.2 |
| Explicit · 1440×920 | Incoming freight | Unloaded at dock 3 | 10/10 | 49.7 / 49.8 |
| Explicit · 390×844 | Incoming freight | Unloaded at dock 3 | 10/10 | 49.7 / 49.8 |

Bare mode used `dui map PROJECT`. Explicit mode used `dui map PROJECT --entry src/App.tsx` plus one documented input for the leaf hook. Source inputs do not select or create the external boundary. Timings run from completion of each source write through visibility of the new exact heading and two browser animation frames. Both browsers observed the same ten saves per mode. The p95 is nearest-rank.

[Raw samples](results.json) · [Measured harness](harness.cjs) · [Binary hash](binary.sha256)
