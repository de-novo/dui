## Cal.com event-types page extracted from the workspace root

The production Next.js page is the explicit entry. Its layout chain is outside this measurement. Native Chrome opens the authenticated route on the pinned local application. The source model derives translated copy from the project's Lingo manifest and JSON catalog. The initial language is the inferred static preview default. A separate control supplies only a Dutch request-language slot. Both widths show “Create your first event type” by default and “Maak uw eerste evenement aan” in the Dutch control.

The archived input supplies the local test session, query state and the empty search filter. It contains no translated strings or translation-expression overrides. The error state is a forced request failure with negative content assertions. An independent fixture verifies a different default language, an explicit override, an unavailable language and an unresolved-key diagnostic.

| Viewport | State | Exact | Within 2 | Within 20 |
|---|---|---:|---:|---:|
| 1440×920 | populated | 6.120% | 6.204% | 10.838% |
| 1440×920 | loading | 0.000% | 0.003% | 8.247% |
| 1440×920 | error | 8.089% | 8.123% | 10.616% |
| 1440×920 | empty | 8.090% | 8.122% | 10.618% |
| 390×844 | populated | 12.351% | 12.515% | 28.300% |
| 390×844 | loading | 0.026% | 0.048% | 0.267% |
| 390×844 | error | 24.942% | 25.051% | 31.289% |
| 390×844 | empty | 0.005% | 0.054% | 30.993% |


Pixel comparisons use the full native-sized mounted content viewport. The reference includes application and development overlays. Full-page visual parity still fails. Changes to native overlay state or entry scope can change the ratio independently of product changes.

| Viewport | Catalog saves seen | Deadline | Median | p95 | ≤66 ms | Evidence |
|---|---:|---:|---:|---:|---:|---|
| 1440×920 | 10/10 | 5,000 ms | 2504.9 ms | 3021.3 ms | 0/10 | [Native](native-empty-1440.png) · [Mounted](empty-1440.png) · [Dutch control](empty-nl-1440.png) · [Video](catalog-1440.webm) |
| 390×844 | 10/10 | 5,000 ms | 2533.2 ms | 2945.8 ms | 0/10 | [Native](native-empty-390.png) · [Mounted](empty-390.png) · [Dutch control](empty-nl-390.png) · [Video](catalog-390.webm) |

Each save changes only the English JSON catalog. The timer runs from completed file write to the updated mounted heading and two animation frames. Tests, builds, Chrome capture and timing ran on the same Boat Linux VM. M1 coordinated the run and transferred evidence. The release build used the same apps, crates and docs trees as f1fb297. The raw report records the binary SHA-256 and the product commit.

[Raw samples, input/model hashes and PNG digests](summary.json)
