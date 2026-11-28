# Cal.com full-route comparison with matched inputs

Both clients used the same local test user and the same ordered query page. Chrome visited the pinned Next application with a local authenticated session. For the populated query, the benchmark selected two records from the local backend and returned that page in the app's tRPC batch envelope. The identical page object was stored in the model's documented source inputs. Hashes cover the complete JSON page and records. Empty used the same envelope with zero records. Loading held the native query open and supplied a pending query with null data. Error returned HTTP 500 and supplied a failed query with null data. No credentials or response records are included in this evidence.

The default whole-app map found 51 screens and planned 102 cells without a browser. The selected route was `/event-types`; no component-entry shortcut was used. This comparison uses explicit session and query state. In the earlier [bare map](../cal-wrapper/README.md), the composed route correctly stopped at its server-session guard.

**Provenance.** The upstream pin was `ae027bb70e694e2d2c44569f398d6cbcee0389b1`. Code commit `1e881294604ec5d51765a0bb78081ba7e55b8b09` includes #477 and the product tree of #480. All Linux builds, maps, Chrome 151 screenshots and save timings ran on Boat VM `bx_3y7qswvw`. M1 handled coordination and transfer. [Binary SHA-256, state assertions, page hashes and raw timing samples](measurements.json)

| State | Desktop within RGB tolerance 2 | Mobile within RGB tolerance 2 | Critical-content result at both widths |
|---|---:|---:|---|
| populated | 8.15% | 23.85% | Pass. Both visible list entries match Chrome in order: Benchmark Deep Dive, then Benchmark Intro. |
| loading | 80.77% | 68.47% | Fail. Chrome shows a visible pulse. The card reaches the authored skeleton branch but displays a component placeholder. |
| empty | 8.14% | 23.86% | Fail. Chrome shows “Create your first event type”. The card reaches the empty component but omits its message. |
| error | 8.14% | 23.86% | Negative evidence only. Chrome received the forced 500 and omitted both titles; no positive error sentinel is declared. The card reaches the same empty component as the empty state. |

**Save to visible.** Each populated route observed 10/10 source edits within five seconds. Desktop median/p95 was 470.3/908.1 ms; mobile was 176.1/884.6 ms. Both pages observed the same writes. The timer stopped after the marker appeared in the selected card and two animation frames elapsed. Comparison uses unchanged mounted card markup at exactly 1440×920 or 390×844.

**Static extraction.** A source optional read now short-circuits on known nullish input. The previous `pages.0.eventTypes.length` placeholder appeared for both loading and error. The two branches now select different declared components. Supplied runtime data remains necessary for authentication and private event rows. Unknown receivers stay unresolved.

**Remaining imports.** Neither `InfiniteSkeletonLoader` nor `EmptyScreen` is present in the post-#477 model component catalog. The former uses a self-package subpath without an explicit source export or a matching alias in the app's tsconfig. The UI package does declare an exact source export for the latter, but its installed package link is hoisted above the selected `apps/web` root and points outside that root. #477 resolves a workspace dependency only from a linked, source-backed package inside the selected project root. Localization also remains unresolved. A high loading-state pixel ratio therefore does not establish loading-state usability.

| State | Desktop reference and card | Mobile reference and card |
|---|---|---|
| populated | [Chrome](chrome-populated-desktop.png) · [Card](card-populated-desktop.png) | [Chrome](chrome-populated-mobile.png) · [Card](card-populated-mobile.png) |
| loading | [Chrome](chrome-loading-desktop.png) · [Card](card-loading-desktop.png) | [Chrome](chrome-loading-mobile.png) · [Card](card-loading-mobile.png) |
| empty | [Chrome](chrome-empty-desktop.png) · [Card](card-empty-desktop.png) | [Chrome](chrome-empty-mobile.png) · [Card](card-empty-mobile.png) |
| error | [Chrome](chrome-error-desktop.png) · [Card](card-error-desktop.png) | [Chrome](chrome-error-mobile.png) · [Card](card-error-mobile.png) |

Mounted populated/loading transitions: [desktop video](states-desktop.webm) · [mobile video](states-mobile.webm).
