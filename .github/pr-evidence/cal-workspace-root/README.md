# Cal.com workspace root and full-route controls

A release build on Boat Linux combined workspace selection at `0ede423` with the locale-preview implementation at `0b7b9dc`. The pinned source was `ae027bb`. The workspace map used `appRoot: "apps/web"` without an explicit page entry. It discovered 79 Next route declarations and composed 78 source-model screens. The bare CLI reported 51 static screens and 102 planned cells. The viewer selected `route:/event-types` from that archive.

The local reference used an authenticated synthetic account with Europe/London as its saved timezone. Independent fresh Chrome contexts in Europe/London showed the populated route without a timezone dialog. A Europe/Paris context for the same account opened the timezone confirmation. The dismissed control used Escape in that same tab. All three native observations contained the Next development portal. The selected card used the identical synthetic event titles, an empty search filter and a frozen session. The renderer also needed three explicit no-error inputs for the class error boundary. Without those inputs, the full-route model stopped at its unknown error branch. No translated text was supplied.

| Populated state | Native vs repeat, within 2 | Mounted vs London, within 2 / within 20 | Mounted vs Paris, dialog open / dismissed, within 2 |
|---|---:|---:|---:|
| 1440×920 | 99.995% | 70.54% / 91.83% | 6.11% / 70.54% |
| 390×844 | 99.975% | 48.74% / 83.69% | 13.90% / 48.74% |

At both widths the mounted route displayed both benchmark titles in order. The empty route displayed the project catalog heading. The loading card did not expose Chrome’s skeleton classes. The error card incorrectly reused the empty heading. Its mobile frame was undersized, so it has no strict parity score. Native overlay state changes the scores substantially with the same binary.

`beforeWorkspaceSelection` is an older sparse populated frame on this same London reference. It leaves 311,371 desktop and 96,791 mobile pixels outside tolerance 2, compared with 390,260 and 168,733 for the published full-route mounts above. The closer count is not an improvement. Its binary digest was not retained. The frame’s list actions are source tokens, and the full-route save trials do not name an edited control.

Of ten file writes at each size, six completed within five seconds on desktop and seven on mobile. None completed within 66 ms, and all-trial p95 exceeded five seconds at both sizes. One additional desktop marker appeared at 5,415 ms. The timing includes write completion through selected-card visibility. Native Chrome, viewer, release build, mounted comparisons and timings ran on Boat. M1 coordinated the run and transferred evidence.

| Viewport | Matched reference and card | Independent native controls |
|---|---|---|
| 1440×920 | [Chrome](reference-1440.png) · [Mounted](mounted-1440.png) | [Repeat](reference-repeat-1440.png) · [Open](open-1440.png) · [Dismissed](dismissed-1440.png) |
| 390×844 | [Chrome](reference-390.png) · [Mounted](mounted-390.png) | [Repeat](reference-repeat-390.png) · [Open](open-390.png) · [Dismissed](dismissed-390.png) |

[Raw counts, timings, semantic assertions and image hashes](summary.json) · [DOM geometry, clipping ancestors, computed font and paint](geometry.json)
