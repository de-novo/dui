# Project-independent style mapping foundation v1

[English](../en/style-mapping-v1-checklist.md) · [简体中文](../zh-CN/style-mapping-v1-checklist.md) · [한국어](../ko/style-mapping-v1-checklist.md)

Astra 6.2 adjudicates. Grok 4.7 Fast collects sources and measurements. Completion requires all three gates across four platforms.

- [x] Verify data-only registration of a new platform column and a webview alias on Boat.
- [x] Register read, draw and loss cells for all 16 meanings on web, iOS, Android and macOS. Seven toolkit columns load from data. The registry suite passed 5/5 on Boat, including the staged webview aliases and source-located unsupported draws. [Registry tests](../../experiments/platform-style-rules/registry.test.mjs)
- [ ] Attach independent reference, candidate, repeated reference and discriminating negative controls to all 64 cells. Pass when the candidate difference stays within repeat variation at both widths. Otherwise record the row, platform, source expression and measured loss. Hold cells with blank or indistinguishable controls.
- [ ] Confirm zero project-specific rules by a scoped inventory and automated checks on reusable rules and generic fixtures. Random renaming/value substitution passed; the full audit is in progress.
- [ ] After v1, verify Windows, Linux and GPUI columns. Then measure affected-card invalidation and paired 66 ms outcomes.

## Pixel evidence ledger

P means the fixture passed, L denotes loss beyond repeat variation, and — means pending. Existing web measurements use a max-channel RGB delta threshold of 20. Web counts below give full-frame mismatches at 390/1440; repeated references had zero such pixels at both widths. The archived image recheck supersedes its restrictive first trial.

| ID | Web (390/1440) | iOS | Android | macOS |
|---|---|---|---|---|
| flow.block | P 0/0 | — | — | — |
| flow.inline | P 0/0 | — | — | — |
| layout.axis | P 0/0 | — | — | — |
| layout.grid | P 0/0 | — | — | — |
| layout.overlay | P 0/0 | P | L 672/672 | — |
| text.run | L 2808/2808 | — | — | — |
| image.fit | P 0/0 | — | — | — |
| control.edit | L 1332/1332 | — | — | — |
| control.action | L 960/960 | — | — | — |
| list.items | L 4583/4583 | — | — | — |
| scroll.axis | P 0/0 | — | — | — |
| navigation.destination | L 623/623 | — | — | — |
| style.winner | P 0/0 | — | — | — |
| style.default | L 2352/2352 | — | — | — |
| length.resolve | L 2832/1152 | — | — | — |
| paint.order | P 0/0 | — | — | — |

[Web](../../experiments/wrapper-followup/web-measure/evidence/results.json) · [image.fit](../../experiments/wrapper-followup/image-recheck/results.json) · [iOS](../../experiments/wrapper-followup/ios/README.md) · [Android](../../experiments/wrapper-followup/android/README.md) · [Registry](../../experiments/platform-style-rules/README.md)

## Web image-fit evidence

The archive replay matched its Chrome reference on all 30 combinations of five fit modes, three decoded PNGs and two viewports. All ten mode pairs separated on at least one input. The 16×4 ledger counts this as one web cell. Twelve web rows in the original paired run were unchanged controls. Their pixels describe the existing card path, so they provide no estimate of a wrapper effect. [390px](../../experiments/style-wrapper-round2/fit/plate-paired-390.png) · [1440px](../../experiments/style-wrapper-round2/fit/plate-paired-1440.png) · [JSON](../../experiments/style-wrapper-round2/fit/results.json)

[원인 분석 / Cause analysis](style-loss-causes.md)
