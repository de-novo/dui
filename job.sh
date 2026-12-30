export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0
r(){ echo "-- $*"; if cargo test --locked -q "$@" > $OUT/last.log 2>&1; then :; else bad=1; echo "FAILED $*"; fi; cat $OUT/last.log >> $OUT/tests.log; grep "test result\|--- FAILED\|panicked at\|^error" $OUT/last.log | grep -v "ok. 0 p" | tail -30 || true; }
r -p dui --bins
r -p dui --test browserless_expand_cli
r -p dui --test followed_page -- measured_texts first_picture state_that_draws
r -p dui-render-browserless
echo "-- LINT"; cargo clippy --locked --workspace --all-targets --keep-going -q -- -D warnings > $OUT/lint.log 2>&1 || { bad=1; echo "LINT FAILED"; grep -A8 "^error" $OUT/lint.log | head -40; }
cargo clippy --locked -q --workspace -- -D warnings -D clippy::unwrap_used >> $OUT/lint.log 2>&1 || { bad=1; echo "SECOND LINT FAILED"; }
node_modules/.bin/tsc --project tsconfig.json || bad=1
R=$(dirname "$(rustup which --toolchain 1.100.1 rustc)"); PATH=$R:$PATH cargo run --locked -q -p dui-check --example worker-rules 2>&1 | tail -4 || { bad=1; echo "WORKER RULES DIFFER"; }
echo "END bad=$bad"; exit $bad
