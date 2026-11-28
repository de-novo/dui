# Cal.com event types on Boat

Source commit `4cdfcef`, Cal.diy pin `ae027bb`, Boat Linux x86_64. A clean frozen Yarn install created the application's actual workspace links. The default whole-app CLI run produced 51 screens and 102 planned cells. Both screen widths used the production archive viewer. The matched-state run supplied session/query values through supported project source inputs.

| State | RGB within 2, 1440×920 | RGB within 2, 390×844 | Observed content |
|---|---:|---:|---|
| Populated | 8.150% | 23.235% | Both event titles in native order |
| Loading | 0.013% | 0.137% | Nine mounted list-item nodes. The Card lacks Chrome’s pulse styling and still has unresolved skeleton text. |
| Empty | 8.135% | 1.093% | The app-root card shows an unresolved empty component. Chrome shows the empty-state message. |
| Error | 8.135% | 23.245% | Native query returned HTTP 500. The authored route has no dedicated positive error sentinel. |

Native Chrome and the model shared a local test-user identity and the same two ordered query records. SHA-256 values for the user identity and canonical query payloads are recorded in [measurements.json](measurements.json). The loading reference held the query and required a visible animated skeleton before capture. The card retained its original shadow markup and filled each exact viewport during pixel comparison.

| Explicit event-listing source entry | Before files / components | After files / components | Resolved package sources |
|---|---:|---:|---|
| App root | 1 / 10 | 24 / 38 | Same-package loading component |
| Workspace root | 83 / 108 | 121 / 154 | Loading component and exported sibling empty component |

Default mapping of the entire workspace stops at the pinned TypeScript installation's unsupported synchronous API. The workspace comparison above selects the same listing entry explicitly. Both root controls use only static extraction. Before counts came from the earlier Boat VM. All final state and save measurements used one release build on `bx_fa33quej`.

Without supplied state the genuine authentication guard remains unresolved. Both widths showed zero event titles and missed all ten protected-content edits in the 5-second observation window. With supplied inputs the mounted card displayed every edit. Ten desktop saves had median 967.0 ms and nearest-rank p95 1,145.8 ms. Ten mobile saves had median 604.7 ms and p95 1,093.6 ms. Timing runs from completing the file write to observing its marker and waiting two animation frames.

| Width | Bare card | Configured native / card | State video |
|---|---|---|---|
| 1440×920 | [Bare](bare-desktop.png) | [Loading native](chrome-loading-desktop.png) · [Loading card](card-loading-desktop.png) · [Populated card](card-populated-desktop.png) | [Desktop](states-desktop.webm) |
| 390×844 | [Bare](bare-mobile.png) | [Loading native](chrome-loading-mobile.png) · [Loading card](card-loading-mobile.png) · [Populated card](card-populated-mobile.png) | [Mobile](states-mobile.webm) |

All sixteen native and configured card images are included beside this report. Remaining app-root boundaries include sibling UI imports, translations and hook-owned state.
