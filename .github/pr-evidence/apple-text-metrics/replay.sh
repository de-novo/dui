#!/bin/bash
# Run from the repo root. --recorded uses the lossless native captures.
set -euo pipefail
proof=.github/pr-evidence/apple-text-metrics
tool=${1:?path to draw-models}
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-text.XXXXXXXX")
trap 'rm -r "$out"' EXIT
case "${2:-}" in
    "")
        bash "$proof/capture.sh" "$out"
        node "$proof/check.mts" "$tool" "$out" capture
        diff -qr "$proof/captures" "$out/captures"
        ;;
    --recorded) node "$proof/check.mts" "$tool" "$out" ;;
    *) echo "usage: replay.sh DRAW_MODELS [--recorded]" >&2; exit 2 ;;
esac
diff -qr "$proof/draws" "$out/draws"
for f in images.tsv fractions.tsv scores.tsv findings.json;do
  cmp "$out/$f" "$proof/$f"
done
node "$proof/clips.mts"
