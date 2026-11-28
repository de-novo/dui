# Homepage painter changes on three public web routes

This experiment measures transfer to the shadcn-admin 403 page, the dui.sh canvas demo and the anonymous Obora login page at 1440×920 and 390×844. Each pair shares one capture of the public default route, one serialized light-DOM tree, the same source IDs, selectors already resolved by Chrome, and the same Taffy binary. The baseline uses the painter from commit 0df6022 and the code at that commit's 1.2× approximation of normal line height. The candidate uses the shared homepage painter, including nested absolute positioning, overflow and stacking, native form-control paint and direct text paint. It sizes auto-width selects from captured option advances and insets and resolves normal line heights from font bounding-box metrics when present. Each JSON row reports the number of affected nodes.

This path is browser-assisted. A clean anonymous browser supplies rendered DOM, typed styles, actual image dimensions, font-face CSS and Canvas advances. The projection runs in a blank page at the reference origin, where Chrome loads fonts and paints the model boxes. Dynamic application scripts only run in the reference. The reference boxes and screenshot are stored separately from renderer inputs. Source extraction, shadow-tree contents, SVG primitives, pseudo-elements, iframe documents, and full CSS layout are outside this transfer test. Visibility means the light-DOM box intersects the viewport and its CSS visibility is visible; this includes the body and may include occluded or transparent rectangles. Paired measurements are within one snapshot at each width; dynamic external pages may change between runs.

One unscrolled sample per route and width on Boat Linux x86_64, Chrome at DPR 1. The JSON records the exact Chrome version, model hash and counts. Pixel mismatch uses the fraction of the full viewport where any RGB channel differs by more than 20, and passes at no more than 1%. A geometry pass requires all four rectangle coordinates within 1 CSS px. Image columns are Chrome reference, previous projection, updated projection.


## Result

| Route | Width | Mismatch before → after | Boxes within 1px before → after |
|---|---:|---:|---:|
| shadcn | 1440 | 1.623% → 1.623% | 1/11 → 1/11 |
| demo | 1440 | 1.011% → 0.873% | 25/496 → 25/496 |
| obora | 1440 | 2.264% → 2.276% | 2/27 → 2/27 |
| shadcn | 390 | 2.937% → 2.952% | 1/11 → 1/11 |
| demo | 390 | 12.209% → 11.163% | 26/87 → 26/87 |
| obora | 390 | 8.586% → 8.571% | 2/27 → 2/27 |

The desktop demo crossed the 1% threshold in this pair, bringing the total from 0/6 to 1/6. Its 25/496 visible boxes within tolerance show how a full-viewport pixel score can pass despite many mispositioned elements. The mobile demo improved by 1.045 percentage points; shadcn and Obora stayed over threshold at both widths. Stable replay across fresh app loads has not been established. The separate initial-HTML probe found no body text for shadcn and demo, and 76 text characters on Obora. All six transfer scores use the same runtime-assisted input protocol.

## Reproduce

Build the locked release binary from `experiments/home-source-layout`. Prepare a scratch directory with its node_modules (Playwright), the binary at target/release/home-layout, these three experiment scripts, and the current homepage paint.mjs alongside project.mjs. Save the baseline capture.mjs via `git show 0df6022:experiments/home-source-layout/capture.mjs > prior-capture.mjs`. For each route name (shadcn, demo, obora) and width (1440, 390), run `node sample.mjs ROUTE WIDTH` then `node project.mjs ROUTE WIDTH prior-capture.mjs`. Run `python score.py` with Pillow to produce the two evidence sheets and JSON files. Captures require public asset access and Chrome at /usr/bin/google-chrome.
