#!/usr/bin/env bash
# Run at the repository root on macOS with the npm dependencies installed.
set -euo pipefail
export CARGO_BUILD_JOBS=6 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export PYTHONDONTWRITEBYTECODE=1
root="$PWD"
proof="$root/.github/pr-evidence/ios-shadow-contracts"
out=${1:?supply a new scratch directory outside the checkout}
mkdir "$out"
out=$(cd "$out" && pwd)
before=12d0d7862062f9cbc6e221713edbc33e04aaf7eb
pin=8792ab23351f6e44887ea4083f3a07d4a3085c29
product=13b27fc13b7c1816623047533fbaaf49fc951e8f
git diff --exit-code "$product" -- crates tools adapters rules schemas scripts Cargo.lock Cargo.toml
for phase in before pin; do
    dir="$out/$phase"
    mkdir "$dir"
    git archive "${!phase}" Cargo.toml Cargo.lock package.json crates tools rules schemas adapters/native-map scripts/platforms |
        tar xf - -C "$dir"
    ln -s "$root/node_modules" "$dir/node_modules"
    (cd "$dir"; CARGO_TARGET_DIR="$dir/target" npm run build:native-map)
done
export CARGO_TARGET_DIR="$root/target"
npm run build:native-map
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml
node --test scripts/platforms/convert-open-apple.test.mjs
python3 "$proof/sheets.py" "$out" "$out/before" "$out/pin" "$root"
xcrun --sdk macosx swiftc "$proof/reference.swift" -o "$out/reference"
for size in 390x844 1440x920; do
    "$out/reference" "$out/$size/facts.json" "$out/$size/macos.png"
done
python3 "$proof/verify.py" "$out"
python3 "$proof/residuals.py" "$root" "$out"
(cd "$out"; shasum -a 256 -c "$proof/replay.sha256")
