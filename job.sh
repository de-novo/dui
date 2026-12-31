set -euo pipefail
rustup target add wasm32-unknown-unknown
npm run build:native-map
cargo build --locked -p dui-native-map --example compose-drawing --example android-looks
cargo build --locked -p dui-check --example motion-host
target/debug/examples/compose-drawing --stored > "$OUT/compose-bitmaps.json"
cmp fixtures/native-drawing/compose-bitmaps.json "$OUT/compose-bitmaps.json"
echo "Compose bitmap document matches byte for byte"
cargo test --locked -p dui-native-map --example android-looks
cargo test --locked -p dui-check --example motion-host
cargo test --locked -p dui-native-map --example native-map-tools -- --test-threads=2
cargo clippy --locked -p dui-native-map -p dui-check --all-targets -- -D warnings
