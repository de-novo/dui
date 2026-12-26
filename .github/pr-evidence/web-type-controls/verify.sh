#!/usr/bin/env bash
# Run at the repository root with locked dependencies and Chrome for Testing.
# Optional second argument: the parent captures, or its draw-models binary.
set -euo pipefail
export DUI_CHROME="${DUI_CHROME:-$HOME/Library/Caches/ms-playwright/chromium_headless_shell-1260/chrome-headless-shell-mac-arm64/chrome-headless-shell}"
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export DUI_DRAW_BOXES=1
g=adapters/render-gpui
e=.github/pr-evidence/web-type-controls
out=${1:?fresh output directory}
parent=${2:-}
test ! -e "$out"
git rev-parse HEAD
date -u
npm --prefix adapters/render-web run generate
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir target
bash "$e/replay.sh" "$out" "$PWD/target/debug/draw-models"
for width in 390 1440; do
  cmp "$out/ledger-$width.json" "$g/fixtures/picture-verdicts.json"
done
if [[ -n "$parent" && -f "$parent" && -x "$parent" ]]; then
  tool=$parent
  parent="$out/parent"
  mkdir -p "$parent"
  ln -s "$(cd "$out/390/models" && pwd)" "$parent/models"
  for width in 390 1440; do
    height=844
    if [[ "$width" == 1440 ]]; then height=920; fi
    mkdir -p "$parent/$width/dui"
    for file in "$parent"/models/*.json; do
      [[ "$file" = *--unresolved.json ]] && continue
      printf '%s\t%s\t%s\t%s\n' "$file" "$parent/$width/dui/${file##*/}.png" "$width" "$height"
    done > "$parent/$width.tsv"
    "$tool" "$parent/$width.tsv"
  done
fi
node "$e/rgb.mjs" "$out" "$parent"
node "$e/geometry.mjs" "$out" "$parent"
for table in source inputs cells controls; do
  cmp "$out/$table.tsv" "$e/$table.tsv"
done
if [[ -n "$parent" ]]; then
  cmp "$out/fallbacks.tsv" "$e/fallbacks.tsv"
  cmp "$out/rgb.tsv" "$e/rgb.tsv"
  cmp "$out/before-after.tsv" "$e/before-after.tsv"
  cmp "$out/geometry.tsv" "$e/geometry.tsv"
fi
npm run generate:column
npm run docs:column
npm run support:matrix
npm run check:column
npm run docs:column -- --check
npm run support:matrix -- --check
node "$e/integration.mjs"
git diff --exit-code -- adapters/render-web/fixtures adapters/render-gpui/fixtures rules docs
date -u
