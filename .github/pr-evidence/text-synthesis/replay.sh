#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
: "${DUI_CHROME:?Path to Chrome for Testing}"
: "${COMPOSE_CAPTURE:?Directory containing retained compose/drawn fonts and pictures}"
COMPOSE_CAPTURE=$(cd "$COMPOSE_CAPTURE" && pwd)
export COMPOSE_CAPTURE
export DUI_DRAW_BOXES=1 CARGO_BUILD_JOBS=3 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
P=adapters/render-gpui
proof=.github/pr-evidence/text-synthesis
out=$(mktemp -d "${DUI_PROOF_PARENT:-${TMPDIR:-/tmp}}/dui-font.XXXXXXXX")
out=$(cd "$out" && pwd)
work=$(mktemp -d "$out/build.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
echo "Results $out"
git diff --exit-code HEAD -- crates adapters scripts rules schemas "$proof"
git rev-parse HEAD > "$out/head"
"$DUI_CHROME" --version | tee "$out/version"
export CARGO_TARGET_DIR="$work/target"
draw="$CARGO_TARGET_DIR/debug/draw-models"
cargo build --locked -p dui
cargo build --locked -p dui-core --example expand_controls
npm run build:native-map
cargo build --locked --manifest-path "$P/tools/draw-models/Cargo.toml"
cargo test --locked -p dui-native-map --example native-map-tools android_proofs::compose_items
node "$proof/web.mjs" "$out" "$CARGO_TARGET_DIR/debug/dui" "$draw"
# Keep the platform comparator's fixed target paths inside the disposable tree.
git archive HEAD adapters scripts rules schemas "$proof" package.json tsconfig.json | tar -xf - -C "$work"
ln -s "$PWD/node_modules" "$work/node_modules"
mkdir -p "$work/target/android-host/compose"
ln -s "$COMPOSE_CAPTURE" "$work/target/android-host/compose/drawn"
(
 cd "$work"
 node "$proof/compose.mjs" "$out" --tool "$draw"
)
node "$proof/compare.mjs" "$out"
node "$proof/check.mjs" "$out"
node "$proof/contrast.mjs" "$out" > "$out/contrast.tsv"
