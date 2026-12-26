#!/bin/bash
# Rebuild the archive in scratch from both real draw-models binaries. The
# retained clips and this replay must independently decode to the same frames.
set -euo pipefail
proof=$(cd "$(dirname "$0")" && pwd)
before=${1:?path to draw-models at f25d4a34d}
after=${2:?path to draw-models at b6bb64693}
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-visuals.XXXXXXXX")
trap 'rm -r "$out"' EXIT
mkdir "$out/raw"
xcrun --sdk macosx swiftc "$proof/reference.swift" -o "$out/reference"
"$out/reference" "$out/raw"
for stage in before after; do
    node "$proof/draw.mts" "$out/raw" "${!stage}"
    status=0
    node "$proof/compare.mts" "$out/raw" > "$out/$stage.log" 2>&1 || status=$?
    cat "$out/$stage.log"
    # The old binary must reproduce every historical failure, including the
    # final assertion on the first incomplete palette series.
    cmp "$out/raw/scores.tsv" "$proof/$stage.tsv"
    if [[ $stage == before ]]; then
        test "$status" = 1
        grep -q 'incomplete or failing secondary comparisons' "$out/$stage.log"
    else
        test "$status" = 0
    fi
    mkdir "$out/$stage-png"
    mv "$out/raw/"*.png "$out/raw/"*.png.json "$out/$stage-png/"
done
node "$proof/visuals.mts" --create "$out" "$out/visuals"
cmp "$proof/visuals/frames.tsv" "$out/visuals/frames.tsv"
node "$proof/visuals.mts"
