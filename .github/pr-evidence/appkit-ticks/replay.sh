#!/bin/bash
# From the repository root, after building native-map, expand_controls and draw-models.
set -euo pipefail
proof=$(cd "$(dirname "$0")" && pwd)
before=${1:?previous expand_controls}
after=${2:?current expand_controls}
tool=${3:?path to draw-models}
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-ticks.XXXXXXXX")
trap 'rm -r "$out"' EXIT
for host in reference insets typography;do
    xcrun --sdk macosx swiftc "$proof/$host.swift" -o "$out/$host"
done
for w in 390 1440; do
    h=844
    if [[ $w == 1440 ]]; then h=920; fi
    for scale in 1 2; do
        dir="$out/${w}x${h}-$scale"
        mkdir -p "$dir"
        for host in reference insets; do
            "$out/$host" "$dir" "$w" "$h" "$scale"
        done
        for round in 1 2 3; do
            "$out/typography" "$dir" "$w" "$h" "$scale"
            shasum -a 256 "$dir"/{paragraphSpacingBefore,fixedGlyphAdvance,fontLeading}-*.rgba > "$dir/sdk-$round"
            cmp "$dir/sdk-1" "$dir/sdk-$round"
        done
        node "$proof/insets.mts" "$dir" "$tool" "$w" "$h" "$scale"
        cat "$dir/results.tsv" >> "$out/axes.tsv"
        node "$proof/typography.mts" "$dir" "$tool" "$w" "$h" "$scale"
        cat "$dir/text.tsv" >> "$out/typography.tsv"
        cat "$dir/metrics.tsv" >> "$out/metrics.tsv"
    done
done
for table in axes typography metrics; do
    tail -n +2 "$proof/$table.tsv" | cmp - "$out/$table.tsv"
done
node "$proof/render.mts" "$out" "$before" "$tool" before
node "$proof/render.mts" "$out" "$after" "$tool" after
node "$proof/check.mts" "$out"
node "$proof/clips.mts"
