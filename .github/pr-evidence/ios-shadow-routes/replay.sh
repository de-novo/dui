#!/usr/bin/env bash
# Run from the repository root with Node dependencies installed and an empty scratch path.
set -euo pipefail
export CARGO_BUILD_JOBS=6 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
root=$PWD
proof=$root/.github/pr-evidence/ios-shadow-routes
baseline=fc86c33fde75e4c705854c44da90cb3203c7bf68
out=${1:?supply a new directory outside the repository}
mkdir "$out"
out=$(cd "$out" && pwd)
old=$out/old
mkdir "$old"
git diff --exit-code "$baseline" HEAD -- .github/pr-evidence/ios-shadow-contracts
(cd "$proof/../ios-shadow-contracts" && shasum -a 256 -c SHA256SUMS)
git archive "$baseline" Cargo.toml Cargo.lock package.json crates tools rules schemas adapters/native-map scripts/platforms |
    tar xf - -C "$old"
ln -s "$root/node_modules" "$old/node_modules"
(cd "$old" && CARGO_TARGET_DIR="$old/target" npm run build:native-map)
export CARGO_TARGET_DIR=$root/target
npm run build:native-map
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml
cargo test --locked -p dui-native-map --test ios_shadows
node --test scripts/platforms/convert-open-apple.test.mjs
python3 -B "$proof/replay.py" "$root" "$old" "$out"
python3 -B "$proof/audit.py" "$root" "$old" "$out"
cmp "$out/routes.tsv" "$proof/routes.tsv"
