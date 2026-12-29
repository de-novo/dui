#!/usr/bin/env bash
# From the repository root with Node 26 and a local Chrome for Testing.
set -euo pipefail
out=${1:?fresh evidence directory}
dir=.github/pr-evidence/web-css-units
export DUI_CHROME="${DUI_CHROME:-$HOME/Library/Caches/ms-playwright/chromium_headless_shell-1260/chrome-headless-shell-mac-arm64/chrome-headless-shell}"
mkdir "$out"
git rev-parse HEAD
"$DUI_CHROME" --version
node "$dir/scope.mjs" > "$out/scope.txt"
cargo test --locked -p dui-expand --test cascade -- absolute_lengths:: --nocapture --test-threads=1 > "$out/inventory.log" 2>&1 || { tail -20 "$out/inventory.log" | cut -c1-200;exit 1; }
node "$dir/host.mjs" "$out/host"
node "$dir/audit.mjs" "$out/inventory.log" "$out/host" "$out/ids"
bash .github/pr-evidence/web-decoration-insets/clips.sh "$out/host"
for item in inputs properties values winners; do cmp "$dir/$item.tsv" "$out/ids/$item.tsv"; done
for w in 390 1440; do cmp "$dir/$w-after.png" "$out/host/$w-after.png"; done
awk -F'\t' 'NR==1||$8!="equal"' "$out/ids/computed.tsv" | cmp "$dir/exceptions.tsv" -
cat "$out/host/390.tsv" "$out/host/1440.tsv" > "$out/observed.tsv"
tail -n +2 "$dir/effects.tsv" | cmp "$out/observed.tsv" -
