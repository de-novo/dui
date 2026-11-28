# Obora login archive replay

Chrome 151.0.7922.108 on Boat Linux, 1×, light preference, en-US. The reference is the anonymous, hydrated public login page. The production card uses the actual HTML adapter and production canvas card at main 0234313. The research replay consumes that same v1 body tree, literal text and props, plus the source stylesheet and nine archived Korean font subsets. It restores semantic browser elements, SVG namespaces, form controls, native CSS layout and source-declared autofocus. Its stylesheet sidecar is additional input. No reference geometry, screenshot, private repo or live widget feeds either candidate.

| Whole viewport | Production v1 card | Research replay | Research vs static HTML control |
|---|---:|---:|---:|
| 390×844 | 95.340% | 8.553% | 0 / 329,160 |
| 1440×920 | 98.838% | 2.125% | 0 / 1,324,800 |

The metric counts pixels with a maximum RGB-channel difference above 20. The static control independently loads the sanitized original HTML with scripts removed and the same local CSS and fonts. It isolates source replay accuracy. The hydrated comparison still fails the 1% target at both widths. Its 260×70 widget is instantiated at runtime and absent from the archived source tree. Hydration also changes the form height from 457.25 to 462.25 CSS pixels at 390, shifting the centered content. The public reference can change between runs. Exact source digests, counts, reference geometry and screenshot triptychs are in [evidence](evidence).

## Reproduce

On a Linux verification machine with Chrome, Playwright, Pillow and the pinned checkout, stage public inputs with `python3 intake.py INPUT`. Run `dui map INPUT` and use its reported archive directory. Use the adjacent card harness and bundled production renderer to capture the reference and baseline with component ID `index.html#document`. Then run `node source-card.mjs ARCHIVE INPUT OUTPUT` and `python3 score.py OUTPUT`. The optional `node viewport-check.mjs` records anonymous geometry only. The browser is an opt-in verification dependency.
