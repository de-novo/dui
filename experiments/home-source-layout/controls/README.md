## Source-sized controls and nested paint on the static homepage

Both viewport sizes passed the 1% screen threshold in three separate captures each. The paired comparison uses the same pinned English dark homepage assets, unscrolled, with its script disabled. One Boat Linux x86_64 VM ran Taffy 0.16, Fontconfig, Skia text measurement and Chrome 151.0.7922.108 at DPR 1. A pixel differs if any RGB channel changes by more than 20.

| Source sizing | Painter | 390×844 changed pixels / 329,160 | 1440×920 changed pixels / 1,324,800 |
|---|---|---:|---:|
| Prior | Prior | 8,463 (2.571%) | 13,014 (0.982%) |
| Updated | Prior | 6,546 (1.989%) | 6,232 (0.470%) |
| Prior | Updated | 4,132 (1.255%) | 10,655 (0.804%) |
| Updated | Updated | 2,153 (0.654%) | 3,682 (0.278%) |

**Sizing.** The source adapter measures the widest source option for an auto-width select, adds its CSS padding and borders, and allows 20 CSS px for the native dropdown indicator with native appearance. In a separate zero-padding, zero-border fixture, switching appearance from native to none reduced intrinsic width by exactly 20 CSS px for each of nine font-size and label combinations. This is a measured Linux Chrome parameter. For normal line height the adapter uses Skia's font bounding ascent and descent. Visible border boxes within 1 CSS px on every coordinate increased from 28/35 to 30/35 on mobile and from 26/38 to 28/38 on desktop.

**Paint.** The updated painter nests absolute boxes at their predicted coordinates, preserving ancestor overflow, rounded clipping, backdrop filters and stacking order. It paints native selects and simple buttons. For an element with one text child, it uses the browser to draw the text in the predicted content box with source padding and alignment. For a single predicted line, it preserves the single line at paint time. Font shaping, rasterization, line breaking inside that box, control appearance and compositing depend on Chrome. Taffy computes the outer boxes before Chrome starts. The oracle DOM and its measured rectangles are read separately for verification. This is an experimental static HTML source adapter.

**Repeatability.** With unchanged source models and boxes, the three final launches differed on 2,153, 2,152 and 2,153 pixels at 390, and on 3,682 pixels each at 1440. Mobile prior counts were 8,463, 8,276 and 8,276, so the first-run values in the table are paired observations. See [mobile captures](checked-390.png), [desktop captures](checked-1440.png), [indicator fixture results](indicator.json), and the two ablation JSON files for regional counts and box metrics.

### Reproduce

Start from a checkout of the research branch. On Linux install Node 24, npm, Cargo, Fontconfig, the fixture fonts (DejaVu Sans, Liberation Sans and CJK fallback), Chrome at /usr/bin/google-chrome and Python with Pillow. Run from the repository root. The scratch copy keeps the prior harness adjacent to its pinned Node modules. The current Rust geometry binary is common to all four cells.

```sh
x=$(mktemp -d)
cp -R experiments/home-source-layout/. "$x"
mkdir "$x/site"
git archive 0df6022 site | tar -x -C "$x"
git show 0df6022:experiments/home-source-layout/source.mjs >"$x/prior-source.mjs"
git show 0df6022:experiments/home-source-layout/capture.mjs >"$x/prior-capture.mjs"
cd "$x"
npm ci
cargo build --locked --release
node controls/indicator.mjs calibration.json

for w in 390 1440; do
  h=920
  if [ "$w" = 390 ]; then h=844; fi
  mkdir "m$w"
  (
    cd "m$w"
    touch blank.html
    node ../prior-source.mjs ../site "$w" "$h" >prior-model.json
    node ../source.mjs ../site "$w" "$h" >model.json
    ../target/release/home-layout <prior-model.json >prior.json
    ../target/release/home-layout <model.json >repaired.json
    cp repaired.json sizes.json
    cp prior.json paint.json
    node ../prior-capture.mjs prior-model.json ../site prior
    cp geometry.json prior-geometry.json
    node ../prior-capture.mjs model.json ../site sizes
    cp geometry.json sizes-geometry.json
    node ../capture.mjs prior-model.json ../site paint
    cp geometry.json paint-geometry.json
    node ../capture.mjs model.json ../site repaired
    cp geometry.json repaired-geometry.json
    python3 - <<'PY'
import json
from pathlib import Path
geometry = json.loads(Path("geometry.json").read_text())
for mode in ("prior", "sizes", "paint"):
    geometry["results"][mode] = json.loads(Path(mode+"-geometry.json").read_text())["results"][mode]
Path("geometry.json").write_text(json.dumps(geometry))
PY
    python3 ../followup/score.py
    for n in 2 3; do
      mkdir "repeat$n"
      (cd "repeat$n"; touch blank.html; cp ../prior.json ../repaired.json .
       node ../../prior-capture.mjs ../prior-model.json ../../site prior
       node ../../capture.mjs ../model.json ../../site repaired)
    done
    python3 ../controls/repeats.py ../results . repeat2 repeat3 --candidate repaired.png
  )
done
```
