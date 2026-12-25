#!/bin/bash
# Run at repository root after building the tools listed in README.md.
set -euo pipefail
out=target/apple-text
mkdir -p "$out"
evidence=.github/pr-evidence/apple-text-fitting
for src in "$evidence"/source/*/pictures/*.png; do
  dest=target/${src#"$evidence"/source/}
  mkdir -p "$(dirname "$dest")"
  if [[ ! -f $dest ]]; then cp "$src" "$dest"; fi
  cmp "$src" "$dest"
done
# Link only artifacts already built by the draw-models Cargo build.
deps=adapters/render-gpui/target/debug
paths=()
while IFS= read -r dir; do paths+=(-L "dependency=$dir"); done < <(
  find "$deps" -type d \( -name out -o -name deps \)
)
rustc --edition 2024 .github/pr-evidence/apple-text-fitting/viewports.rs -o "$out/draw-models" \
  "${paths[@]}" --extern image="$(find "$deps" -name 'libimage-*.rlib' | head -1)" \
  --extern serde_json="$(find "$deps" -name 'libserde_json-*.rlib' | head -1)"
for host in iphone uikit appkit; do
  filter=text-style-title,text-style-tight,text-style-loose,space-first,space-second,space-ranks
  if [[ $host == appkit ]]; then filter=text-before-space,text-not-tightened; fi
  for mode in gpui omit; do
    dest="$out/$mode-$host"
    tool=adapters/render-gpui/target/debug/draw-models
    if [[ $mode == omit ]]; then tool="$out/draw-models"; fi
    APPLE_HOST=$host node adapters/render-gpui/scripts/compare-platform-pictures.mjs \
      --host "$host-values" --filter "$filter" --out "$dest" --json "$dest.json" \
      --tool "$tool" > "$dest.log"
  done
done
"$out/draw-models" > "$out/measurements.tsv"
