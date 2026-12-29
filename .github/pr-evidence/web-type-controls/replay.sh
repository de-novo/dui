#!/usr/bin/env bash
# From the repository root with the Web adapter and draw-models already built.
set -euo pipefail
out=${1:?new output directory}
tool=${2:?draw-models executable}
: "${DUI_CHROME:?Chrome for Testing executable}"
export DUI_DRAW_BOXES=1
e=.github/pr-evidence/web-type-controls
g=adapters/render-gpui
v=adapters/render-web
mkdir "$out"
node "$v/dist/check.js" --match '^style\.font(VariantCaps|Palette|Synthesis(Weight|Style|SmallCaps|Position))='
node "$e/direct.mjs" "$out/source"
for w in 390 1440; do
  h=844
  if [[ "$w" == 1440 ]]; then h=920; fi
  cp "$g/fixtures/picture-verdicts.json" "$out/ledger-$w.json"
  draw=(cargo run --locked -q -p dui-check --example gpui-pictures -- --tool "$tool"
        --width "$w" --height "$h" --line-height 24)
  "${draw[@]}" --dir "$v/fixtures/cell-sets" --filter style.fontVariantCaps,style.fontPalette,style.fontSynthesis \
    --out "$out/$w" --json "$out/results-$w.json" --verdicts "$out/ledger-$w.json"
  "${draw[@]}" --dir "$v/fixtures/pictures" \
    --filter style.fontVariantCaps,style.fontPalette,style.fontSynthesis,style.fontFeatures,style.fontVariationAxes \
    --out "$out/other-$w" --json "$out/other-$w.json"
  node "$e/variants.mjs" "$out/$w/models" "$out/variants-$w"
  "${draw[@]}" --dir "$out/variants-$w" --out "$out/$w/controls" --json "$out/checks-$w.json"
done
node "$e/audit.mjs" "$out" "$out/source"
node "$e/record.mjs" "$out" "$out/source"
