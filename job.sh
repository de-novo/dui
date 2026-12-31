# All tests of followed pages once, and one of them twenty times with other tests as load. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0; mkdir -p $OUT/steps
cargo test --locked -q -p dui --test followed_page --no-run > $OUT/build.log 2>&1 || { tail -30 $OUT/build.log; exit 1; }
set +e
one() { XDIAG=$OUT/steps/$1 cargo test --locked -q -p dui --test followed_page -- $2 > $OUT/$1.log 2>&1; local c=$?; echo "$1 exit $c: $(grep 'test result' $OUT/$1.log)"; grep -A2 "\.\.\. FAILED\|--- FAILED\|panicked at" $OUT/$1.log | cut -c1-500 | head -14; return $c; }
one all "" || bad=1
for i in $(seq 1 20); do one load$i echoes > /dev/null & one sheet$i a_page_without_a_sheet_measures || bad=1; wait; done
echo "END bad=$bad"; exit $bad
