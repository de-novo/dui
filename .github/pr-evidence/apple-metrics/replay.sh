#!/bin/bash
# Fresh local SDK run by default. --recorded reads only the pinned SDK side.
set -euo pipefail
proof=$(cd "$(dirname "$0")" && pwd)
tool=${1:?path to draw-models}
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-metrics.XXXXXXXX")
trap 'rm -r "$out"' EXIT
node --test "$proof/inputs.test.mts"
node "$proof/clips.mts"
case "${2:-}" in
    "")
        xcrun --sdk macosx swiftc "$proof/reference.swift" -o "$out/reference"
        xcrun --sdk macosx swiftc "$proof/corners.swift" -o "$out/corners"
        node "$proof/exceptions.mts" "$tool" "$out" "$out/reference" "$out/corners"
        node "$proof/sizing.mts" "$tool" "$out" "$out/reference"
        diff -qr "$proof/sizing" "$out/sizing"
        node "$proof/check.mts" "$tool" "$out" "$out/reference"
        diff -qr "$proof/captures" "$out/captures"
        diff -qr "$proof/exceptions" "$out/exceptions"
        ;;
    --recorded)
        node "$proof/exceptions.mts" "$tool" "$out"
        node "$proof/sizing.mts" "$tool" "$out"
        node "$proof/check.mts" "$tool" "$out"
        ;;
    *) echo "usage: replay.sh DRAW_MODELS [--recorded]" >&2; exit 2 ;;
esac
cmp "$out/exceptions.tsv" "$proof/after.tsv"
for name in images scores; do
    cmp "$out/$name.tsv" "$proof/$name.tsv"
done
