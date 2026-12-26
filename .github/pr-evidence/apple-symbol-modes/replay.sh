#!/bin/bash
# Run in the repository root with the native-map WebAssembly tool built.
set -euo pipefail
proof=.github/pr-evidence/apple-symbol-modes
tool=${1:?path to draw-models}
dir=$(mktemp -d "${TMPDIR:-/tmp}/dui-symbols.XXXXXXXX")
trap 'rm -r "$dir"' EXIT
xcrun --sdk macosx swiftc "$proof/host.swift" -o "$dir/host"
"$dir/host" "$dir"
node "$proof/draw.mts" "$dir" "$tool"
node "$proof/compare.mts" "$dir"
cmp "$proof/proofs.json" "$dir/proofs.json"
if [[ -n ${2:-} ]]; then (set -C; cat "$dir/scores.tsv" > "$2"); fi
node "$proof/repeat.mts" "$dir"
node "$proof/visuals.mts"
