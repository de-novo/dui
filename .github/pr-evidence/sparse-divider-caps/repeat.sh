#!/bin/bash
# From the repository root, pass a fresh directory for all inputs and render reports.
set -euo pipefail
dest=${1:?pass a fresh directory}
here="$(dirname "$0")"
web=adapters/render-web
gpui=adapters/render-gpui
npm --prefix "$web" run build:validator
npm --prefix "$web" run build
node "$web/dist/check.js" --match '^style\.(row|column)DividerInsetCap(Start|End)=length:percent$'
cargo build --locked --manifest-path "$gpui/tools/draw-models/Cargo.toml" \
  --target-dir "$gpui/target" --bin draw-models
python3 "$here/prepare.py" "$dest"
for size in 390x844 1440x920; do
  for group in cells controls; do
    folder="$dest/$size/$group"
    cargo run --locked -q -p dui-check --example gpui-pictures -- --line-height 24 \
      --width "${size%x*}" --height "${size#*x}" --dir "$dest/$group" \
      --out "$folder" --json "$folder/comparison.json"
  done
done
python3 "$here/verify.py" "$dest" "$dest/comparison.tsv"
