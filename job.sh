# One test of a page that logs an error, five times, and the other tests of pages that are not final. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0; mkdir -p $OUT
cargo test --locked -q -p dui --test followed_page --no-run > $OUT/build.log 2>&1 || { tail -30 $OUT/build.log; exit 1; }
set +e
one() { cargo test --locked -q -p dui --test followed_page -- $2 > $OUT/$1.log 2>&1; local c=$?; echo "$1 exit $c: $(grep 'test result' $OUT/$1.log)"; grep -A1 "\.\.\. FAILED\|--- FAILED\|panicked at" $OUT/$1.log | cut -c1-600 | head -12; return $c; }
for i in 1 2 3 4 5; do one same$i a_page_that_logs_the_same_error || bad=1; done
one unsettled unsettled || bad=1; one broken broken_while_running || bad=1
echo "END bad=$bad"; exit $bad
