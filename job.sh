cd "$GITHUB_WORKSPACE" 2>/dev/null || true; set +e +o pipefail; git rev-parse HEAD
cargo run --locked -p dui-check --example worker-rules -- --write 2>&1 | tail -1
cargo test --locked -p dui --bin dui -- replay_tests served_words >$OUT/unit.txt 2>&1; echo "unit exit $?"; grep -E "^test |^error|panicked" -A6 $OUT/unit.txt | head -60
cargo clippy --locked -p dui --all-targets -- -D warnings >$OUT/clippy.txt 2>&1; echo "clippy exit $?"; grep -A9 '^error' $OUT/clippy.txt | head -40
