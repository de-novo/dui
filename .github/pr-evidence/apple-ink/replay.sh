#!/usr/bin/env bash
# Run with the native map Wasm and pinned windowless renderer.
set -euo pipefail
src=.github/pr-evidence/apple-ink
tool=${1:?supply draw-models}
out=${2:?supply a fresh output directory}
mkdir -p "$out"
xcrun --sdk macosx swiftc -O "$src/Ink.swift" -o "$out/run"
"$out/run" "$out" > "$out/transfer.tsv"
cmp "$src/transfer.tsv" "$out/transfer.tsv"
for width in 390 1440;do
  height=844
  if [ "$width" = 1440 ];then height=920;fi
  for scale in 1 2;do
    node "$src/compare.mts" "$out" "$tool" "$width" "$height" "$scale"
  done
done
cat "$out"/{390,1440}-{1,2}.tsv > "$out/scores.tsv"
cmp "$src/scores.tsv" "$out/scores.tsv"
