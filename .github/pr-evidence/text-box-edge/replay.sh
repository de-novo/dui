#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
: "${DUI_CHROME:?Path to Chrome for Testing}"
export DUI_DRAW_BOXES=1 CARGO_BUILD_JOBS=3 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
mkdir -p target
out=$(mktemp -d "$PWD/target/edge.XXXXXXXX")
echo "Results $out"
git rev-parse HEAD > "$out/head"
"$DUI_CHROME" --version | tee "$out/version"
cargo build --locked -p dui
CARGO_TARGET_DIR="$PWD/target" cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml
node .github/pr-evidence/text-box-edge/pages.mjs "$out" "$PWD/target/debug/dui" "$PWD/target/debug/draw-models"
node .github/pr-evidence/text-box-edge/compare.mjs "$out"
node .github/pr-evidence/text-box-edge/check.mjs "$out"
