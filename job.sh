# The tests of a page over its limit, the ones of pages that never rest, and those of pages that come back. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; mkdir -p $OUT
cargo test --locked -q -p dui --test followed_page --no-run > $OUT/build.log 2>&1 || { tail -30 $OUT/build.log; exit 1; }
cargo test --locked -q -p dui --test followed_page -- at_the_limit > $OUT/limit.log 2>&1; c=$?
grep "test result\|panicked at\|FAILED" -A3 $OUT/limit.log | cut -c1-600; exit $c
