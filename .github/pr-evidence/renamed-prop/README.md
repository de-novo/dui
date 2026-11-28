# Renamed component props in Cal.com

The synthetic inventory component reads two renamed props and has a default that reads an earlier prop. Both desktop and mobile mounted the expected three headings, `Inventory ready`, `quiet` and `gentle`. The independent test also covers a local declaration sharing the prop’s public name and repeated destructured keys with different defaults.

In the pinned Cal.com workspace listing, passing `Icon="link"` now links to the real empty-state component. The code compares the public key at the call site and looks up the corresponding lexical binding inside the component. The slot ID stays stable across this change. Default values, reads and rest parameters use their existing model representations.

## Matched state and translation control

The listing was selected through a workspace-root explicit entry. Native Chrome used a synthetic test session. The supported source-input configuration supplied that user and the same query records to the model. Both ordered event titles remained visible in the populated control. The empty query payload digest matched the native payload.

| Empty state | 1440×920 | 390×844 |
|---|---:|---:|
| Before, mounted headings | 0 | 0 |
| After, without a translation override | `[headline]` | `[headline]` |
| After, with two translated expressions supplied | Create your first event type | Create your first event type |
| Pixels within RGB tolerance 2, without translation override | 8.115% | 0.033% |
| Real component saves reflected | 10/10 | 10/10 |
| Median / nearest-rank p95 | 1,215.6 / 1,771.4 ms | 1,216.4 / 2,179.1 ms |

The localized headline and description are opaque calls to a hook-provided translator. Their English text in the additional control came from the pinned application's locale file and was supplied explicitly. Full-screen pixel agreement remains low. Screenshots capture the exact viewport and preserve the mounted shadow content. The ten source edits change the empty component itself and use a 5-second deadline. The measurement waits for the selected card's marker and two animation frames. Each state's screen capture and all timings were obtained on the same Linux Boat VM.

| Width | Chrome | Mounted before / after | Locale supplied | Independent fixture | State change |
|---|---|---|---|---|---|
| 1440×920 | [Native](native-desktop.png) | [Before](before-desktop.png) · [After](after-desktop.png) | [English text](localeControl-desktop.png) | [Inventory](fixture-desktop.png) | [Video](states-desktop.webm) |
| 390×844 | [Native](native-mobile.png) | [Before](before-mobile.png) · [After](after-mobile.png) | [English text](localeControl-mobile.png) | [Inventory](fixture-mobile.png) | [Video](states-mobile.webm) |

[Per-state observations, provenance and timing samples](measurements.json)
