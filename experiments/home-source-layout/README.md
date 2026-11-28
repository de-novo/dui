## Source-driven Taffy layout of the dui.sh homepage

The pinned homepage is site/index.html and site/style.css from 97dee3287d9d71441336384490ce83dee6daa24b. Both source extraction and the reference use its static English dark state, before site.js executes. Each width ran on a separate Boat Linux x86_64 VM. One screenshot per variant, Chrome 151.0.7922.108, DPR 1, no scrolling. The threshold counts pixels where any RGB channel differs from Chrome by more than 20. Boxes pass if x, y, width and height are all within 1 CSS px. The visible sample includes the body.

| Source-model layout | 1440×920 pixel mismatch | Visible boxes passing | 390×844 pixel mismatch | Visible boxes passing |
|---|---:|---:|---:|---:|
| Previous Taffy adapter | 21.84% | 0/38 | 38.63% | 0/35 |
| New adapter, grid disabled | 20.59% | 5/38 | 34.52% | 6/35 |
| New adapter, inline disabled | 22.87% | 0/38 | 37.39% | 0/35 |
| New adapter, inline and grid enabled | 12.93% | 23/38 | 35.40% | 6/35 |

For the hero grid, the largest rectangle-coordinate error fell from 211.92 to 0.03 CSS px at 1440 and from 325.29 to 37.46 at 390. Across all eleven grid containers including offscreen elements, the new adapter placed one within tolerance at 1440 and zero at 390. At 390 enabling grid improved the hero box but worsened whole-viewport mismatch by 0.88 percentage points compared to the new adapter with grid disabled. Neither complete screen met the 1% threshold. The showcase screenshot is visibly missing from the desktop projection. Source image intrinsic sizing and mobile text/layout remain candidates for the residual error. Supporting flex and size mappings also changed between the old and new adapters, so the disabled-feature rows are the appropriate comparisons for individual features.

### Inputs and rendering

The experimental source model is generated from source files by htmlparser2, css-tree, css-select and a fixture-scoped cascade/units resolver. Taffy 0.16 receives a JSON tree with source IDs, styles, text and independent Fontconfig/Skia whole-string and word advances. Source measurement resolved the sans and mono stacks to DejaVu Sans and the Arial stack to Liberation Sans. Inline layout approximates line boxes using wrapping Taffy rows. Grid supports the homepage's implicit tracks, repeat counts, auto-fit and minmax. The adapter passed separate checks for mixed inline text, fixed repeat, auto-fit and disabled controls.

Model generation, font advances and Taffy geometry run before Chrome starts. The final image still uses Chrome to rasterize source paint properties, text (including its final wrapping) and local images at the predicted rectangles. A separate page loads the pinned HTML/CSS to supply the verification screenshot and rectangles. Neither DOM rectangles nor computed styles enter the model. The model builder is a research HTML adapter outside production dui map and v1. The result measures a static source state; it has a different input, painter and box denominator from the earlier live-page experiment.

### Reproduction

With Node 24, npm, Cargo, Fontconfig, /usr/bin/google-chrome, Python and Pillow, run these commands from this directory. Use a scratch working directory for the generated models and captures.

```sh
npm ci
cargo build --locked --release
cargo build --locked --release --manifest-path ../live-app-parity/Cargo.toml
python3 check-layout.py ./target/release/home-layout
experiment=$PWD
site_dir=$(cd ../../site && pwd)
cd "$(mktemp -d)"
touch blank.html
node "$experiment/source.mjs" "$site_dir" 1440 920 >model.json
"$experiment/../live-app-parity/target/release/app-boxes" <model.json >stock.json
"$experiment/target/release/home-layout" <model.json >fixed.json
"$experiment/target/release/home-layout" --no-inline <model.json >no-inline.json
"$experiment/target/release/home-layout" --no-grid <model.json >no-grid.json
node "$experiment/capture.mjs" model.json "$site_dir" stock no-grid no-inline fixed
python3 "$experiment/score.py"
```

Repeat in a fresh scratch directory with 390 844. The evidence directory contains both comparison sheets and the underlying counts for all variants.
