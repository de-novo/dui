# Image fit modes

Fixed study of cover, contain, fill, none and scale-down. The candidate is the archive-enabled wrapper `buildPlan` / `replay` on the schema v1 production card. The reference is an independent HTML document with the same fixed 48×32 box. Viewports are 390×844 and 1440×920. Channel delta is 20. No threshold was changed after capture.

Browser: Chrome/151.0.7922.108. Node v24.22.1. Boat bx_aej8h4ec.

## Fixture

Three authored PNGs use four corner colors and one magenta off-center block on a field that is not the box background `#e7e1d6`. Landscape is 96×48, portrait is 48×96, and the small asset is 16×16. The files are original pixel marks. Predicted identical geometries, from the CSS concrete object size, are recorded in `precheck.json`.

Pairwise Chrome separation: each mode differed from every other mode on at least one captured input.

| Pair | Captures that differed |
|---|---|
| cover, contain | 390:landscape, 390:portrait, 390:small, 1440:landscape, 1440:portrait, 1440:small |
| cover, fill | 390:landscape, 390:portrait, 390:small, 1440:landscape, 1440:portrait, 1440:small |
| cover, none | 390:landscape, 390:small, 1440:landscape, 1440:small |
| cover, scale-down | 390:landscape, 390:portrait, 390:small, 1440:landscape, 1440:portrait, 1440:small |
| contain, fill | 390:landscape, 390:portrait, 390:small, 1440:landscape, 1440:portrait, 1440:small |
| contain, none | 390:landscape, 390:portrait, 390:small, 1440:landscape, 1440:portrait, 1440:small |
| contain, scale-down | 390:small, 1440:small |
| fill, none | 390:landscape, 390:portrait, 390:small, 1440:landscape, 1440:portrait, 1440:small |
| fill, scale-down | 390:landscape, 390:portrait, 390:small, 1440:landscape, 1440:portrait, 1440:small |
| none, scale-down | 390:landscape, 390:portrait, 1440:landscape, 1440:portrait |

## Modes

| Mode | Accepted | Failed checks |
|---|---|---|
| cover | yes | — |
| contain | yes | — |
| fill | yes | — |
| none | yes | — |
| scale-down | yes | — |

Acceptance requires the fixture separation above, decoded intrinsic sizes, the 48×32 box, ink within 1px of the predicted visible content, nonblank content, fit/crop/whole residuals within the same-run Chrome repeat, an archive repeat within that repeat, and the fixed wrong-mode control. A wrong mode may match when the two modes are not distinguishable on that image.

## Confusion

Each cell counts archive renders whose nearest Chrome fit box, under the same channel delta, was that column alone. An exact tie is left out of every column; the nearest set is in `results.json`. At both widths every archive frame matched its own Chrome mode with 0 fit-box mismatches, and the same-run repeats were 0. The uncounted ties are the mathematically identical pairs: contain with scale-down on the landscape and portrait assets, cover with none on the portrait asset, and none with scale-down on the small asset. Both distances in each of those ties are 0. Every non-identical archive-to-Chrome distance is at least 338 fit-box pixels.

### 390

| Archive \\ nearest | cover | contain | fill | none | scale-down |
|---|---:|---:|---:|---:|---:|
| cover | 2 | 0 | 0 | 0 | 0 |
| contain | 0 | 1 | 0 | 0 | 0 |
| fill | 0 | 0 | 3 | 0 | 0 |
| none | 0 | 0 | 0 | 1 | 0 |
| scale-down | 0 | 0 | 0 | 0 | 0 |

### 1440

| Archive \\ nearest | cover | contain | fill | none | scale-down |
|---|---:|---:|---:|---:|---:|
| cover | 2 | 0 | 0 | 0 | 0 |
| contain | 0 | 1 | 0 | 0 | 0 |
| fill | 0 | 0 | 3 | 0 | 0 |
| none | 0 | 0 | 0 | 1 | 0 |
| scale-down | 0 | 0 | 0 | 0 | 0 |

## Comparison captures

Each plate puts the independent Chrome reference beside the archive replay. The rows show the three source sizes and the columns show the five fit modes. Captures use the authored CSS and a decoded archive PNG. The v1 model by itself omitted the fit declaration.

[390px comparison](plate-paired-390.png) · [1440px comparison](plate-paired-1440.png) · [Raw frames](raw/) · [Per-case measurements](results.json)

## Reproduce

Use the recorded Chrome build and Node version above. From the repository root, install the locked harness dependencies and bundle the production card from the same source revision. The committed fixture models supply the extraction input.

```sh
npm ci --ignore-scripts --prefix experiments/wrapper-followup/web
npm ci --ignore-scripts --prefix experiments/run39-rule-fixtures
NODE_PATH="$PWD/experiments/run39-rule-fixtures/node_modules" experiments/run39-rule-fixtures/node_modules/.bin/esbuild apps/canvas/src/features/model/modelDocument.ts --bundle --format=iife --global-name=dui --outfile=experiments/run39-rule-fixtures/bundle.js
node experiments/style-wrapper-round2/fit/fit.mjs precheck
node experiments/style-wrapper-round2/fit/fit.mjs
sh experiments/style-wrapper-round2/fit/paired-plates.sh
```

The measured bundle digest is recorded in `results.json`. Set `BUNDLE` to an existing bundle and `CHROME` to the browser executable when reusing a capture host. The plate command uses ImageMagick and DejaVu Sans.
