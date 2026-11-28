# Project-independent style mapping foundation v1

[English](../en/style-mapping-v1-checklist.md) · [简体中文](../zh-CN/style-mapping-v1-checklist.md) · [한국어](../ko/style-mapping-v1-checklist.md)

Astra 6.2 adjudicates. Grok 4.7 Fast collects sources and measurements. Completion requires all three gates across four platforms.

- [x] Verify data-only registration of a new platform column and a webview alias on Boat.
- [x] Register read, draw and loss cells for all 16 meanings on web, iOS, Android and macOS. Seven toolkit columns load from data. The registry suite passed 5/5 on Boat, including the staged webview aliases and source-located unsupported draws. [Registry tests](../../experiments/platform-style-rules/registry.test.mjs)
- [ ] Attach independent reference, candidate, repeated reference and discriminating negative controls to all 64 cells. Pass when the candidate difference stays within repeat variation at both widths. Otherwise record the row, platform, source expression and measured loss. Hold a missing or blank positive render or an indistinguishable negative. An authored empty-list negative remains valid when it differs from the populated reference.
- [ ] Confirm zero project-specific rules by a scoped inventory and automated checks on reusable rules and generic fixtures. Random renaming/value substitution passed; the full audit is in progress.
- [ ] After v1, verify Windows, Linux and GPUI columns. Then measure affected-card invalidation and paired 66 ms outcomes.

## Pixel evidence ledger

P means a passing wrapper fixture, L a measured wrapper loss, C a captured control, and — pending paired evidence. A C value reports thresholded pixel differences but cannot establish neutral-field replay. Counts are whole-frame mismatches at 390/1440 with a maximum RGB-channel delta above 20. Both reference repeats have zero such pixels for the recorded web and Android pairs. Android uses Robolectric SDK 33 native Canvas. Its general fixture replay takes the operation name while its separate overlay experiment reads the clipping policy. On web the overlay pixel correction consumed a parent margin from length.resolve.

| ID | Web (390/1440) | iOS | Android | macOS |
|---|---|---|---|---|
| flow.block | C 0/0 | — | C 0/0 | — |
| flow.inline | C 0/0 | — | C 70/70 | — |
| layout.axis | C 0/0 | — | C 0/0 | — |
| layout.grid | P 0/0 | — | C 972/972 | — |
| layout.overlay | C 0/0 | P | L 672/672 | — |
| text.run | C 2808/2808 | — | C 0/0 | — |
| image.fit | P 0/0 | — | C 0/0 | — |
| control.edit | C 1332/1332 | — | C 249/249 | — |
| control.action | C 960/960 | — | C 321/321 | — |
| list.items | C 4583/4583 | — | — | — |
| scroll.axis | C 0/0 | — | C 0/0 | — |
| navigation.destination | C 623/623 | — | — | — |
| style.winner | P 0/0 | — | C 0/0 | — |
| style.default | C 2352/2352 | — | C 320/320 | — |
| length.resolve | C 2832/1152 | — | C 0/0 | — |
| paint.order | C 0/0 | — | C 0/0 | — |

[Web](../../experiments/wrapper-followup/web-measure/evidence/results.json) · [image.fit](../../experiments/wrapper-followup/image-recheck/results.json) · [iOS](../../experiments/wrapper-followup/ios/README.md) · [Android](../../experiments/wrapper-followup/android/README.md) · [Registry](../../experiments/platform-style-rules/README.md)

## Web image-fit evidence

The archive replay matched its Chrome reference on all 30 combinations of five fit modes, three decoded PNGs and two viewports. All ten mode pairs separated on at least one input. The 16×4 ledger counts this as one web cell. Twelve web rows in the original paired run were unchanged controls. Their pixels describe the existing card path, so they provide no estimate of a wrapper effect. [390px](../../experiments/style-wrapper-round2/fit/plate-paired-390.png) · [1440px](../../experiments/style-wrapper-round2/fit/plate-paired-1440.png) · [JSON](../../experiments/style-wrapper-round2/fit/results.json)


The earlier web arms produced nine matches and seven differences. The four-platform completion gate counts the cells that exercised their own mapped meaning. [Evidence and causes](style-loss-causes.md) · [Android comparisons](../../experiments/style-wrapper-round2/android/README.md) · [Check both ledgers](../../experiments/style-wrapper-round2/checklist.mjs)
