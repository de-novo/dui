#!/usr/bin/env bash
# Run from a clean checkout with the repository dependencies installed.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
proof=.github/pr-evidence/east-asian-spacing
gpui=adapters/render-gpui
head=$(git rev-parse HEAD)
git diff --exit-code "$head" -- crates adapters scripts rules schemas Cargo.toml Cargo.lock
export DUI_CHROME="${DUI_CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
export DUI_CHROMIUM="$DUI_CHROME" DUI_DRAW_BOXES=1
export CARGO_BUILD_JOBS=3 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
out=$(mktemp -d "${DUI_PROOF_PARENT:-${TMPDIR:-/tmp}}/dui-east.XXXXXXXX")
out=$(cd "$out" && pwd)
echo "Evidence directory $out"
echo "$head" > "$out/head"
"$DUI_CHROME" --version | tee "$out/version"
work=$(mktemp -d "$out/build.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
export CARGO_TARGET_DIR="$work/target"
mkdir "$out/syntax"
node "$proof/probe.mjs" "$out/syntax"
node "$proof/controls.mjs" "$out"
cargo build --locked -p dui
node "$proof/cases.mjs" "$out" "$CARGO_TARGET_DIR/debug/dui"

cargo build --locked --manifest-path "$gpui/tools/draw-models/Cargo.toml"
"$CARGO_TARGET_DIR/debug/draw-models" "$out/gpui.tsv"
node "$proof/compare.mjs" "$out"
node "$proof/check.mjs" "$out"
