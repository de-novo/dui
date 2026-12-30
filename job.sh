# Generates the worker rules of one commit and runs their tests.
rustup toolchain install 1.100.1 --profile minimal -t wasm32-unknown-unknown > $OUT/rustup.log 2>&1
cargo run --locked -q -p dui-check --example worker-rules -- --write; echo "rules $?"; git diff --stat; git diff --binary > $OUT/rules.patch
export CARGO_PROFILE_DEV_DEBUG=0; cargo test --locked -q -p dui-check --example worker-rules 2>&1 | grep "test result\|FAILED\|panicked"; cargo test --locked -q -p dui-render-browserless --lib 2>&1 | grep "test result\|FAILED\|panicked"
