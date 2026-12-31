set -euo pipefail
head=$(git rev-parse HEAD)
npm ci --prefix adapters/render-web
manifest=adapters/render-web/model-validator/Cargo.toml
for rev in 845ae8036d9250473ec5ebad7ea73e745b9b3343 "$head"; do
  git switch --detach "$rev"
  npm --prefix adapters/render-web run build:validator
  npm --prefix adapters/render-web run build
  cargo test --locked --manifest-path "$manifest" --lib mixed_rows -- --nocapture
  npm --prefix adapters/render-web run check:fixtures
  echo "$rev: compared generator rows and all stored files"
done
cargo clippy --locked --manifest-path "$manifest" --all-targets -- -D warnings
file=adapters/render-web/fixtures/cell-sets/style.anchor.json
sed -i '/^  "cells": {/a\    "style.anchorUnused=none": {},' "$file"
if cargo test --locked --manifest-path "$manifest" --lib mixed_rows -- --nocapture >"$OUT/orphan.log" 2>&1; then
  echo "unexpected pass for an orphaned fixture"
  exit 1
fi
grep -F 'unproduced cell set entries:' "$OUT/orphan.log" | grep -F 'style.anchorUnused=none'
git restore -- "$file"
