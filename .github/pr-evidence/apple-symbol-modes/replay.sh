#!/bin/bash
# Run in the repository root with the native-map WebAssembly tool built.
set -euo pipefail
proof=.github/pr-evidence/apple-symbol-modes
cargo run --locked -p dui-check --example apple-proofs -- records
if [[ ${1:-} == --check-records ]]; then exit 0; fi
tool=${1:-${CARGO_TARGET_DIR:-adapters/render-gpui/tools/draw-models/target}/debug/draw-models}
node --test "$proof/modes.test.mts"
dir=$(mktemp -d "${TMPDIR:-/tmp}/dui-symbols.XXXXXXXX")
trap 'rm -r "$dir"' EXIT
xcrun --sdk macosx swiftc "$proof/host.swift" -o "$dir/host"
"$dir/host" "$dir"
node "$proof/draw.mts" "$dir" "$tool"
cargo run --locked -p dui-check --example apple-proofs -- compare "$dir"
cmp "$proof/proofs.json" "$dir/proofs.json"
if [[ -n ${2:-} ]]; then (set -C; cat "$dir/scores.tsv" > "$2"); fi
node "$proof/repeat.mts" "$dir"
node "$proof/visuals.mts"
