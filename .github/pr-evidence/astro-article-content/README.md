# AstroPaper article verification

Tested product commit `f04f2dacd31b923c0100381314ceeb8a1edd954a` on the #456 merge into main (`78a5b5e`). Pinned upstream was `satnaing/astro-paper@217c4e3362aa481951a6e1cc8ebde4a468f1074c` (MIT). Linux builds, browser capture, and hot saves ran on retained Boat VM `bx_fa33quej`. M1 handled coordination and transfer. The binary and source-model hashes are in [results.json](results.json).

| Width and height | Article content before → after | Reference heading and main | Ordered table cells | RGB exact | All RGB channels within 2 | Saves reflected | Median / p95 (ms) |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1440×920 | 34/45 → 43/45 | 45/45 | 6/6 table routes | 1.00% | 86.31% | 10/10 | 1586.6 / 2208.4 |
| 390×844 | 34/45 → 43/45 | 45/45 | 6/6 table routes | 0.59% | 78.68% | 10/10 | 1351.7 / 1417.5 |

Bare `dui map` read built static HTML. The run returned `browser: null`. The viewer drew that versioned model. Chrome independently opened the upstream static build and the mounted viewer. No external state or query inputs were supplied.

The content check requires route heading and main, matched native headings, visible paragraphs, list items, any inventory-specific sentinels, and ordered table cells. Text normalization folds whitespace and removes heading anchors. The new check also compares each disclosure's summary, initial open state and visible body paragraphs. A closed disclosure kept its summary and hid its paragraph. An open one showed both. Both widths matched all native visible paragraphs.

The two remaining failures are the LaTeX setup and site configuration articles. Their client script appends a “Copy” button to code blocks. Eight reference list items per width include that additional button text. All eight mounted item texts matched JavaScript-disabled reference text after the same normalization. All eight still count as failures against the ordinary reference.

Pixels in [routes.csv](routes.csv) cover the full viewport at unit scale. Each mounted frame passed size, unobstructed corner and unchanged shadow-markup checks. CSS and spacing differences remain. The screenshots below scroll to the expanded disclosure for inspection. The pixel audit uses the initial scroll position.

| Width | Chrome | Mounted | Ten home-heading saves |
|---|---|---|---|
| Desktop | [Reference](reference-disclosure-1440.png) | [Card](mounted-disclosure-1440.png) | [Video](save-1440.mp4) |
| Mobile | [Reference](reference-disclosure-390.png) | [Card](mounted-disclosure-390.png) | [Video](save-390.mp4) |

Latency runs used a debug binary. Both mounted viewports observed the same ten real writes. The timer ended after the new exact heading appeared in the selected shadow root and two animation frames elapsed. Each save had a 6-second deadline. The upstream checkout was clean after restoration.
