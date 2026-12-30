export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 DUI_SKIP_CANVAS=1
cargo clippy --locked --workspace -- -D warnings -D clippy::unwrap_used 2>&1 | tail -5
cargo clippy --locked --workspace --all-targets -- -D warnings 2>&1 | tail -5
DUI_RUST_DOM=1 cargo clippy --locked -p dui-render-browserless --all-targets -- -D warnings 2>&1 | tail -5
cargo test --locked -p dui-render-browserless -p dui-expand --no-fail-fast > $OUT/test.log 2>&1 || { grep -E "FAILED|failed|^error" $OUT/test.log | head -40; exit 1; }; grep -E "test result" $OUT/test.log | awk '{p+=$4;f+=$6} END{print p" passed, "f" failed"}'
