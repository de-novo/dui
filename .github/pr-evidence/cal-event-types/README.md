# Cal.com event-types route

The bare-map and local Chrome comparison uses dui main `78a5b5e` (includes #468 and #456), pinned Cal.com `ae027bb70e694e2d2c44569f398d6cbcee0389b1`, and one Linux x86_64 Boat VM. Rust binaries were compiled in release mode. Chrome observed the selected mounted production card at 1440×920 and 390×844, with a fullscreen logical viewport, unchanged shadow markup, and no size normalization. The independent Chrome reference ran the application with its local Prisma database, a seeded dummy user session, and a loopback Next dev server. M1 coordinated the run.

| Measurement | 1440×920 | 390×844 |
|---|---:|---:|
| Bare map main, populated Chrome RGB-within-2 | 1,824/1,324,800 (0.1377%) | 82,975/329,160 (25.2081%) |
| Visible event titles on main or candidate through full route | 0/2 | 0/2 |
| Ten edits in actual route leaf, 5-second deadline, main | 0/10 | 0/10 |
| Same ten edits, candidate | 0/10 | 0/10 |
| Populated component using explicit sourceInputs on main | 2/2 | 2/2 |

Bare map discovered 51 screens, planned 102 cells and attached an actual component to the event-types route. It launched no browser. Both route cards fail the semantic gate. Pixel counts for all four reference states are in results.json. A higher count on an unpopulated card can reflect shared background colors. All bare edits missed, so the median and p95 are unavailable.

The candidate preserves children across one unsupported prop at app/layout.tsx:163. The next unsupported prop occurs in the nested page wrapper at app/(use-page-wrapper)/layout.tsx:25. The candidate demonstrates a narrower compiler fix and does not establish end-to-end event-list rendering.

The authenticated Chrome reference validated populated, loading, empty, and forced-HTTP-500 conditions at both sizes. Loading required the target tRPC request to remain pending and a visible skeleton. Error required a recorded 500 and absence of the list/empty messages. The app has no positive error label for this case. The populated Chrome run contains additional upstream seed events beyond the two benchmark titles.

The configured control selected the EventTypesPage component explicitly and bound four model slots. It used the archive sourceInputs path with no transport shim. It showed both titles at both widths. Empty retained an EmptyScreen placeholder. Loading and error produced the same unresolved expression. This control omits the whole-route shell and uses runtime fixture values. Paired configured timings and the independent single-client repeat are in results.json.

The two videos show the selected candidate card in the viewer and fullscreen. All event records and authentication sessions in this audit are local test data. Public artifacts contain no storage state or application source.
