#!/bin/bash
# Run from the repository root after building native-map WebAssembly.
set -euo pipefail
proof=.github/pr-evidence/apple-arrows
tool=${1:?provide a draw-models binary}
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-arrows.XXXXXXXX")
trap 'rm -r "$out"' EXIT
node --test "$proof/forms.test.mts"
case "${2:-}" in
  "") bash "$proof/capture.sh" "$out"; mode=capture ;;
  --recorded) mode=recorded ;;
  *) echo "usage: replay.sh DRAW_MODELS [--recorded]" >&2;exit 2 ;;
esac
node "$proof/direct.mts" "$tool" "$out" "$mode"
if [ "$mode" = capture ];then diff -qr "$proof/captures" "$out/captures";fi
cmp "$out/direct.tsv" "$proof/direct.tsv"
cmp "$out/effects.tsv" "$proof/effects.tsv"
node "$proof/check.mts" "$tool" "$out" "$mode"
diff -qr "$proof/draws" "$out/draws"
cmp "$out/forms.tsv" "$proof/forms.tsv"
cmp "$out/findings.json" "$proof/findings.json"
node "$proof/clips.mts"
