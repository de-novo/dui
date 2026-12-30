set -eo pipefail
npm run build:native-map
failed=0
cargo test --locked -p dui-native-map -p dui-check || failed=1
cargo test --locked -p dui-native-map --example native-map-tools -- --test-threads=2 || failed=1
cargo test --locked -p dui-check --example gpui-pictures || failed=1
cargo test --locked -p dui-check --example flutter-replay -- --test-threads=1 || failed=1
cargo test --locked -p dui-check --example android-controls || failed=1
cargo clippy --locked -p dui-native-map -p dui-check --all-targets -- -D warnings || failed=1
exit "$failed"
