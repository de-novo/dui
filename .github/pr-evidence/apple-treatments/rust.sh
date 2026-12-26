#!/bin/bash
# Run from the repository root with a private Cargo target directory.
set -euo pipefail
out=${1:?scratch directory}
p=.github/pr-evidence/apple-treatments
export CARGO_TARGET_DIR="$out/target"
cargo build --locked -p dui-core --example expand_controls
cp "$CARGO_TARGET_DIR/debug/examples/expand_controls" "$out/expand"
# Keep the evidence test outside the product workspace and use its locked dependencies.
suite=$(mktemp -d "$out/conversion.XXXXXXXX")
cp Cargo.lock "$suite/"
cat > "$suite/Cargo.toml" <<MANIFEST
[workspace]
[package]
name = "apple-conversion-tests"
edition = "2024"
version = "0.0.0"
publish = false
[dependencies]
dui-core = { path = "$PWD/crates/dui-core" }
dui-native-map = { path = "$PWD/crates/dui-native-map" }
[[test]]
name = "conversion"
path = "$PWD/$p/conversion.rs"
MANIFEST
cargo clippy --offline --manifest-path "$suite/Cargo.toml" --tests -- -D warnings
cargo test --locked --offline --manifest-path "$suite/Cargo.toml"
