# shadcn-store users route

Measured product revision `b42d04e` against the public MIT-licensed [shadcn-store fixture](https://github.com/shadcnstore/shadcn-dashboard-landing-template/tree/148234476980e909d85cd857f4e25ad3407c01bc). Linux x86_64 Boat, 4 vCPU, 8 GiB, Chrome 151.0.7922.108 and a debug dui binary. Both measurements used the same pinned upstream checkout and Boat. The reference uses the upstream Next production server. Desktop displays 20 user rows. Mobile displays a list beginning with Hugo Quintero and Diego Sato.

| Mounted /users card | Key visible content | RGB channels within 2 | Heading saves within 6 s | Successful median / p95 |
|---|---|---:|---:|---:|
| Bare map, 1440×920 | Layout placeholder | 45.42% | 0/10 | unavailable |
| Bare map, 390×844 | Layout placeholder | 34.51% | 0/10 | unavailable |
| Explicit initial inputs, 1440×920 | Users heading, table, 0 body rows | 44.37% | 9/10 | 514.8 / 916.8 ms |
| Explicit initial inputs, 390×844 | Users heading, table, 0 body rows | 23.60% | 9/10 | 567.6 / 736.3 ms |

All four rows fail the users-content gate. The two configured captures use documented source inputs for layout and query state. The query response came from calling the fixture app's own demo adapter; the response contains 20 user records. The desktop and mobile source-model cards still omit the user names. Four live viewer tabs observed the same ten file writes. The timing ends at the updated heading and two animation-frame callbacks. One cold save exceeded six seconds for the configured inputs at each viewport, placing the all-trial p95 above six seconds.

Pixel evidence uses the Fullscreen API on the already mounted production frame with the selected logical viewport. All four host bounds match the viewport at unit scale. Edge hit tests reached the frame; the shadow DOM digest stayed unchanged. Exact RGB matches were zero in all four cases. See [per-channel counts](pixel-results.json) and [individual save samples](live.json).

| Evidence | Desktop | Mobile |
|---|---|---|
| Upstream production reference | [PNG](reference-1440.png) | [PNG](reference-390.png) |
| Default card | [PNG](bare-card-1440.png) | [PNG](bare-card-390.png) |
| Configured card | [PNG](fixture-card-1440.png) | [PNG](fixture-card-390.png) |
| Configured save recording | [MP4](fixture-1440.mp4) | [MP4](fixture-390.mp4) |

The bare application selects layout through a context-scoped persisted store created in its provider's lazy state initializer. An explicit initial value reaches the real page with the changes to local JSX, native tag aliases, conditional props and wrapped query inputs. The remaining table blocker is its runtime projection of supplied column descriptors and render callbacks, including the mobile row template. The Next admin table uses a different column declaration and its results are reported separately.
