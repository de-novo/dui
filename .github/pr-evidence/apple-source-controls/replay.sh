#!/bin/bash
# Run at the repository root with a freshly built draw-models binary.
set -euo pipefail
proof=$(cd "$(dirname "$0")" && pwd)
tool=${1:?path to draw-models}
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-source.XXXXXXXX")
trap 'rm -r "$out"' EXIT
xcrun --sdk macosx swiftc "$proof/reference.swift" -o "$out/reference"
xcrun --sdk macosx swiftc -O "$proof/foreground.swift" -o "$out/foreground"
"$out/foreground" > "$out/foreground.tsv"
# Both observed negative runs reject the proposed SwiftUI mapping.
cmp -s "$out/foreground.tsv" "$proof/foreground.tsv" ||
    cmp "$out/foreground.tsv" "$proof/foreground-repeat.tsv"
"$out/reference" "$out"
node --test "$proof/source.test.mts"
node "$proof/draw.mts" "$out" "$tool"
node "$proof/compare.mts" "$out"
cmp "$out/scores.tsv" "$proof/after.tsv"
