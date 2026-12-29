#!/usr/bin/env bash
# Run at the repository root after generating the web fixtures and building
# draw-models. All pictures, temporary verdicts and controls stay in OUT.
set -euo pipefail
out=${1:?new output directory}
tool=${2:?draw-models executable}
: "${DUI_CHROME:?path to Chrome for Testing}"
export DUI_DRAW_BOXES=1
e=.github/pr-evidence/web-decoration-insets
g=adapters/render-gpui
v=adapters/render-web
mkdir "$out"
"$DUI_CHROME" --version
node "$v/dist/check.js" --match '^style\.textDecorationInset(Start|End)='
node "$e/direct.mjs" "$out/chrome"
failed=0
for w in 390 1440; do
  h=844
  if [[ $w == 1440 ]]; then h=920; fi
  cp "$g/fixtures/picture-verdicts.json" "$out/ledger-$w.json"
  draw=(cargo run --locked -q -p dui-check --example gpui-pictures -- --tool "$tool"
        --width "$w" --height "$h" --line-height 24)
  "${draw[@]}" --dir "$v/fixtures/cell-sets" --filter style.textDecorationInset \
    --out "$out/$w" --json "$out/results-$w.json" --verdicts "$out/ledger-$w.json"
  node "$e/variants.mjs" "$out/$w/models" "$out/variants-$w"
  "${draw[@]}" --dir "$out/variants-$w" --out "$out/$w/controls" --json "$out/controls-$w.json"
  node "$e/audit.mjs" "$out/$w" "$out/variants-$w" "$out/audit-$w.json" || failed=1
done
if [[ $failed == 0 ]]; then node "$e/record.mjs" "$out"; fi
exit "$failed"
