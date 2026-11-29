# Indexed factory error title and retry

Public fixture `fixtures/factory-defaults`. The mounted card was checked at both viewports against the native page. Ten source saves were timed on the same card. The save series is the raw measurement, including how many finished within 66 ms.

| Viewport | Fallback title | Retry | Explicit | Empty button | Saves ≤66 ms | Median / p95 |
| --- | --- | --- | --- | --- | ---: | ---: |
| 1440×920 | Could not load the list | Retry type=button | Custom title / Open | none | 0/10 | 91.4 / 100.2 ms |
| 390×844 | Could not load the list | Retry type=button | Custom title / Open | none | 6/10 | 50.9 / 75.1 ms |

An omitted optional title uses the factory string. An explicit title and button stay in front of that fallback. The empty status has no action field, so it draws no button and no placeholder.
