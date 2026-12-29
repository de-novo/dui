#!/bin/bash
set -euo pipefail
proof=.github/pr-evidence/appkit-template-tint
node "$proof/check.mts"
if [[ ${1:-} == --check-records ]]; then exit 0; fi
tool=${1:-${CARGO_TARGET_DIR:-adapters/render-gpui/tools/draw-models/target}/debug/draw-models}
dir=$(mktemp -d "${TMPDIR:-/tmp}/dui-tint.XXXXXXXX")
trap 'rm -r "$dir"' EXIT
xcrun --sdk macosx swiftc "$proof/host.swift" -o "$dir/host"
"$dir/host" "$dir"
node "$proof/draw.mts" "$dir" "$tool"
node "$proof/check.mts" "$dir"
for file in controls.tsv pairs.tsv facts.jsonl styles.jsonl; do
  cmp "$dir/$file" "$proof/$file"
done
node "$proof/clips.mts"
