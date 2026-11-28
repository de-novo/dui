## Document-scoped host lists across four routes

The research Rust matcher now treats a standalone bare `:host` branch as an empty match in an HTML document. Both `:root, :host` and `html, :host` recovered the document element on shadcn, demo and Obora. The homepage contained neither list. The parser uses the already locked cssparser 0.38.0 (zero additional locked packages). The test includes quoted and nested commas and an unsupported sibling pseudo-class. Shadow-tree matching remains unmeasured.

Two Boat Linux x86_64 VMs ran the widths in parallel with Chrome 151.0.7922.108, DPR 1, Lightning CSS 1.33.0, selectors 0.41 via scraper 0.29 and Taffy 0.16. Each pair used one page load, one reference screenshot and identical serialized selector input. The harness restored guards and removed its projection between passes. Each cell gives the percentage of viewport pixels whose largest RGB channel difference from Chrome exceeded 20. Boxes pass when all four rectangle coordinates are within 1 CSS pixel. This opt-in harness uses live DOM, computed styles, and browser font measurement.

| Route | Width | Style stock → fixed | Final stock → fixed | Boxes passing in both | Restored compiled control error |
|---|---:|---:|---:|---:|---:|
| shadcn | 1440 | 1.936% → 0.000% | 1.815% → 1.599% | 1/10 | 0.000% |
| dui | 1440 | 0.025% → 0.025% | 19.486% → 19.486% | 0/37 | 0.000% |
| demo | 1440 | 0.069% → 0.003% | 3.484% → 3.484% | 8/495 | 0.003% |
| obora | 1440 | 2.001% → 0.224% | 1.896% → 2.053% | 1/26 | 0.070% |
| shadcn | 390 | 7.793% → 0.000% | 7.307% → 6.435% | 1/10 | 0.000% |
| dui | 390 | 0.087% → 0.087% | 29.213% → 29.213% | 0/34 | 0.000% |
| demo | 390 | 0.057% → 0.000% | 12.817% → 12.823% | 2/86 | 0.000% |
| obora | 390 | 5.181% → 0.906% | 7.525% → 8.223% | 1/26 | 0.316% |

At the 1% threshold the style stage improved from 4/8 to 8/8. Final screens remained at 0/8. Obora's final mismatch increased at both widths even as its style mismatch declined. The restored control also exhibits some residual difference, so small deltas on live pages are inconclusive. The homepage still has the largest final error at both widths, and no measured box passes there. Prioritize source-driven inline/grid layout on that route.

To reproduce, build both release binaries as described in the live-app-parity experiment, then run its web.mjs with WIDTH and --paired from the same working directory. Run score.py with the same width in that directory. One page load per route and width was measured.
