#!/bin/bash
# Run from the repository root on macOS with native-map and draw-models built.
set -euo pipefail
tool=${1:?provide a draw-models binary}
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-inheritance.XXXXXXXX")
trap 'rm -r "$out"' EXIT
proof=.github/pr-evidence/apple-inheritance
node --test "$proof/scores.test.mts"
bash "$proof/hosts.sh" "$out"
node "$proof/check.mts" "$tool" "$out"
diff -qr "$proof/captures" "$out/captures"
cmp "$proof/scores.tsv" "$out/scores.tsv"
bash "$proof/leading.sh" "$out" "$tool"
cmp "$proof/leading.tsv" "$out/leading.tsv"
bash "$proof/clips.sh"
