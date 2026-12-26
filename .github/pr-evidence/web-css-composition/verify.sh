#!/usr/bin/env bash
# On a designated capture machine, from the root of the same checkout.
set -euo pipefail
out=${1:?fresh output directory}
mkdir "$out"
git rev-parse HEAD > "$out/head"
"${DUI_CHROME:?Chrome for Testing executable}" --version > "$out/chrome-version"
cargo test --locked -p dui-expand --test cascade -- axis_inputs:: --nocapture --test-threads=1 > "$out/scan.log" 2>&1 || {
  tail -30 "$out/scan.log" | cut -c1-240
  exit 1
}
node .github/pr-evidence/web-css-composition/capture.mjs "$out"
