#!/usr/bin/env bash
# Run at the repository root with the native-map Wasm already built.
set -euo pipefail
src=.github/pr-evidence/apple-offscreen
tool=${1:?supply the headless draw-models executable}
out=${2:?supply an empty scratch directory}
mkdir -p "$out"
bash "$src/capture.sh" "$out"
for w in 390 1440;do
  h=844
  if [ "$w" = 1440 ];then h=920;fi
  for scale in 1 2;do
    for host in catalyst appkit;do
      dir="$out/$host-$w-$scale"
      node "$src/Type.mts" "$dir" "$tool" "$w" "$h" "$scale" "$host"
      if [ "$host" = catalyst ];then
        node "$src/ink.mts" "$dir" "$w" "$h" "$scale"
        for sample in "$dir"/*.deflate;do
          cmp "$sample" "$out/appkit-$w-$scale/$(basename "$sample")"
        done
      fi
    done
    dir="$out/arrows-$w-$scale"
    node "$src/arrows.mts" "$dir" "$tool" "$w" "$h" "$scale"
    cmp "$src/margins.tsv" "$dir/margins.tsv"
  done
done
for file in results positions metrics ink arrows;do
  cat "$out"/*/"$file.tsv" > "$out/$file.tsv"
  cmp "$src/$file.tsv" "$out/$file.tsv"
done
cmp "$src/leading.txt" "$out/leading.txt"
