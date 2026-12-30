# All tests of one crate that a draft skips, both lints, then a release build. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0; mkdir -p $OUT/bin
r(){ echo "-- $*"; if cargo test --locked -q "$@" > $OUT/last.log 2>&1; then :; else bad=1; echo "FAILED $*"; fi; cat $OUT/last.log >> $OUT/tests.log; grep "test result\|--- FAILED\|panicked at\|^error" $OUT/last.log | grep -v "ok. 0 p" | tail -30 || true; }
r -p dui --bin dui; r -p dui --test followed_page; r -p dui --test browserless_expand_cli
cargo clippy --locked --workspace --all-targets --keep-going -q -- -D warnings > $OUT/lint.log 2>&1 && echo "LINT 1 OK" || { bad=1; echo "LINT 1 FAILED"; grep -A8 "^error" $OUT/lint.log | head -40; }
cargo clippy --locked -q --workspace -- -D warnings -D clippy::unwrap_used >> $OUT/lint.log 2>&1 && echo "LINT 2 OK" || { bad=1; echo "LINT 2 FAILED"; }
echo "END tests bad=$bad"; unset CARGO_PROFILE_DEV_DEBUG; export CARGO_PROFILE_RELEASE_DEBUG=0
cargo build --release --locked -q -p dui || { echo "BUILD FAILED"; exit 1; }; strip -o $OUT/bin/dui target/release/dui; echo "END bad=$bad"; exit $bad
