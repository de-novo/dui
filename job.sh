# Tests and lints of the exchange between dui and its page worker.
export CARGO_PROFILE_DEV_DEBUG=0; bad=0
t(){ cargo test --locked -q "$@" > $OUT/last.log 2>&1 || { bad=1; echo "FAILED $*"; }; cat $OUT/last.log >> $OUT/tests.log; grep "test result\|--- FAILED\|panicked at\|^error" $OUT/last.log | grep -v "ok. 0 p" | tail -30; }
t -p dui-render-browserless; t -p dui --bins; t -p dui --test browserless_expand_cli
cargo clippy --locked --workspace --all-targets --keep-going -q -- -D warnings > $OUT/lint.log 2>&1 && echo "LINT 1 OK" || { bad=1; echo "LINT 1 FAILED"; grep -A8 "^error" $OUT/lint.log | head -40; }
cargo clippy --locked -q --workspace -- -D warnings -D clippy::unwrap_used >> $OUT/lint.log 2>&1 && echo "LINT 2 OK" || { bad=1; echo "LINT 2 FAILED"; }
echo "END bad=$bad"; exit $bad
