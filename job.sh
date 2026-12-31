# The tests of followed pages, and one of them twenty times with other tests as load. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0; mkdir -p $OUT
cargo test --locked -q -p dui --test followed_page --no-run > $OUT/build.log 2>&1 || { tail -30 $OUT/build.log; exit 1; }
set +e
one() { cargo test --locked -q -p dui --test followed_page -- $2 > $OUT/$1.log 2>&1; local c=$?; echo "$1 exit $c: $(grep 'test result' $OUT/$1.log)"; grep -A1 "\.\.\. FAILED\|--- FAILED\|panicked at" $OUT/$1.log | cut -c1-500 | head -12; return $c; }
one all "" || bad=1
for i in $(seq 1 20); do one load$i echoes > /dev/null & one same$i a_page_that_logs_the_same_error || bad=1; wait; done
cargo test --locked -q -p dui --bin dui viewer:: > $OUT/bin.log 2>&1 || bad=1; grep "test result" $OUT/bin.log
echo "END bad=$bad"; exit $bad
