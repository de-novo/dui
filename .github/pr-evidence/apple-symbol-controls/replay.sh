#!/bin/bash
# Fresh native replay. Both executables must come from the checkout under test.
set -euo pipefail
proof=.github/pr-evidence/apple-symbol-controls
tool=${1:?path to draw-models}
expand=${2:?path to expand_controls}
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-symbols.XXXXXXXX")
trap 'rm -r "$out"' EXIT
xcrun --sdk macosx swiftc "$proof/Automatic.swift" -o "$out/auto"
"$out/auto" > "$out/automatic.tsv"
cmp "$out/automatic.tsv" "$proof/automatic.tsv"
case "${3:-}" in
  "") bash "$proof/capture.sh" "$out" "$tool" "$expand" ;;
  --recorded)
    node "$proof/recorded.mts" "$out" "$tool" "$expand"
    cmp "$out/repeat-hashes.tsv" "$proof/repeat-hashes.tsv"
    cmp "$out/repeat.tsv" "$proof/repeat.tsv"
    ;;
  *) exit 2 ;;
esac
for f in facts.jsonl results.tsv scores.tsv;do
  cmp "$out/$f" "$proof/$f"
done
node "$proof/clips.mts"
