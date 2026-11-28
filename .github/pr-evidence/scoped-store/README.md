# Scoped provider state in shadcn-store

The fresh default route now reaches the real Users heading at both widths. At the parent revision the mounted page stopped at `[layout]`. The page still needs runtime query inputs for its users list. Supplying the data reaches the table shell, but the row callbacks tracked in #461 still omit the 20 user records. Both outcomes fail the user-list content check.

Measured source `2a51e148be91b816baaf59cab8651d4a39dd0716` and upstream `148234476980e909d85cd857f4e25ad3407c01bc` on the same retained Linux x86_64 Boat as [the before measurements](../store-users-b42d04e/README.md). The after binary is a debug build, SHA-256 `a0f76e6e0d25c42b555f787f68f07cf0f5707fb69d885bde0c63d33b6cbc2ece`. Every changed source file was checked against the commit.

| Mount | Heading | Table / body rows | RGB within 2 | Reflected saves | Median / nearest-rank p95 |
|---|---|---:|---:|---:|---:|
| Bare, 1440×920 | Users | 0 / 0 | 44.76% | 10/10 | 1116.5 / 1621.1 ms |
| Bare, 390×844 | Users | 0 / 0 | 28.87% | 10/10 | 893.4 / 1680.3 ms |
| Query inputs, 1440×920 | Users | 1 / 0 | 44.45% | 10/10 | 1508.4 / 1899.7 ms |
| Query inputs, 390×844 | Users | 1 / 0 | 23.46% | 10/10 | 1079.7 / 2085.0 ms |

The bare comparison used the project root with no configuration file. The configured case supplied only the two query responses and their waiting state, including 20 users returned by the upstream demo adapter. Neither case supplied a layout, theme or store value. All four tabs observed the same ten real writes on one VM. Timing began at write completion and ended after the selected shadow DOM displayed the changed heading and two animation-frame callbacks. The six-second deadline had zero misses. These results time a heading update, not table-row painting.

The existing reference PNGs were produced by the pinned upstream Next server on the same Boat. Native-scale screenshots use the mounted viewer frame's Fullscreen API. All four frames passed logical size, edge hit-testing and unchanged shadow-markup checks. Exact RGB matches were zero. A larger visible shell can lower the aggregate pixel score; the heading and user-row checks are independent.

| Evidence | Desktop | Mobile |
|---|---|---|
| Upstream reference | [PNG](../store-users-b42d04e/reference-1440.png) | [PNG](../store-users-b42d04e/reference-390.png) |
| Bare card | [PNG](bare-card-1440.png) · [Video](bare-1440.mp4) | [PNG](bare-card-390.png) · [Video](bare-390.mp4) |
| Query inputs | [PNG](fixture-card-1440.png) · [Video](fixture-1440.mp4) | [PNG](fixture-card-390.png) · [Video](fixture-390.mp4) |

[Ten samples per mount](live.json) · [Pixel numerators and denominators](pixel-results.json) · [Changed source digests](source-digests.txt)
