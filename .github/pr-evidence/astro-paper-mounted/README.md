# AstroPaper mounted route audit

The Linux Boat run compared all 45 routes from the pinned [AstroPaper source](https://github.com/satnaing/astro-paper/tree/217c4e3362aa481951a6e1cc8ebde4a468f1074c) (MIT). The independent inventory includes 17 posts and 15 tags and matches the production build. Bare `dui map` produced 45 attached routes, 90 planned cells, zero captures and a null browser. Chrome independently opened the production site and observed the mounted dui cards.

| Product commit | Viewport | Route heading in main | Critical content | Exact RGB | Within 2/channel | Saves reflected | Median / p95 |
|---|---|---:|---:|---:|---:|---:|---:|
| 726e9fc | 1440×920 | 45/45 | 10/45 | 0.814% | 88.256% | 10/10 | 1087.2 / 1164.0 ms |
| 726e9fc | 390×844 | 45/45 | 10/45 | 0.588% | 78.977% | 10/10 | 884.45 / 1004.7 ms |
| c01c77d | 1440×920 | 45/45 | 10/45 | 0.814% | 88.259% | 10/10 | 1173.5 / 1245.7 ms |
| c01c77d | 390×844 | 45/45 | 10/45 | 0.587% | 78.556% | 10/10 | 964.9 / 1165.3 ms |

Both binaries produced byte-identical source models. Across runs 84 of 90 Chrome/card capture pairs were byte-identical. Pixel percentages aggregate all routes at each width. The strict critical-content gate checks headings, paragraphs and list-item text and the exact order and text of table cells. At each width all headings appeared. Nine routes lost paragraph text, 26 lost list-item text, and only three of six table-bearing routes preserved every cell. These groups overlap. On the home page dates became `[time]`. The article about adding posts retained 42 cells but rendered a superscript as `[sup]` and dropped an inline space.

Chrome 151.0.7922.108, DPR 1, light theme, Linux x86-64, 4 vCPUs and 8 GiB on one Boat VM. Captures used the real mounted frame, requested fullscreen at native scale, verified its origin, dimensions and unobstructed corners, and checked the shadow subtree for changes caused by capture. The RGB threshold allows two intensity levels on each channel at the same pixel coordinate. Each save changed the actual home heading in `src/pages/index.astro`. Both visible-card observers waited for the new text and two animation frames with a six-second deadline. These are debug builds. M1 coordinated transfers and published results.

[Current per-route results](route-rows.csv) · [Earlier per-route results](previous-route-rows.csv) · [Raw save samples, hashes and summary](summary.json)

| Viewport | Home | Article with table | Ten saves |
|---|---|---|---|
| 1440×920 | [Chrome](home-1440-chrome.png) · [dui](home-1440-card.png) | [Chrome](posts-adding-new-posts-in-astropaper-theme-1440-chrome.png) · [dui](posts-adding-new-posts-in-astropaper-theme-1440-card.png) | [Video](save-1440.mp4) |
| 390×844 | [Chrome](home-390-chrome.png) · [dui](home-390-card.png) | [Chrome](posts-adding-new-posts-in-astropaper-theme-390-chrome.png) · [dui](posts-adding-new-posts-in-astropaper-theme-390-card.png) | [Video](save-390.mp4) |
