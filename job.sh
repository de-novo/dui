# Generates the worker rules of one commit and runs the quick tests of what uses them.
rustup toolchain install 1.100.1 --profile minimal -t wasm32-unknown-unknown > $OUT/rustup.log 2>&1
cargo run --locked -q -p dui-check --example worker-rules -- --write; echo "rules $?"; git diff --stat; git diff --binary > $OUT/rules.patch
export CARGO_PROFILE_DEV_DEBUG=0; bad=0
t(){ cargo test --locked -q "$@" > $OUT/last.log 2>&1 || { bad=1; echo "FAILED $*"; }; cat $OUT/last.log >> $OUT/tests.log; grep "test result\|--- FAILED\|panicked at\|^error" $OUT/last.log | grep -v "ok. 0 p" | tail -30; }
t -p dui-check --example worker-rules; t -p dui-render-browserless; t -p dui --test browserless_expand_cli transient_text; t -p dui --bins open_layout; t -p dui --bins live_replies
echo "END bad=$bad"; exit $bad
