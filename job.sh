# The completed tests of the panel change. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0; mkdir -p $OUT
t() { n=$1; shift; "$@" > $OUT/$n.log 2>&1 || bad=1; grep "test result\|--- FAILED\|panicked at\|^error\|left:\|right:" $OUT/$n.log | tail -25 || true; echo "END $n bad=$bad"; }
t panel cargo test --locked -q -p dui --test browserless_expand_cli panel
t layout cargo test --locked -q -p dui-layout
t reads cargo test --locked -q -p dui-layout-reads
t clippy cargo clippy --locked -q -p dui-layout -p dui-layout-reads -p dui --all-targets -- -D warnings
exit $bad
