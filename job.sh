# The tests of followed pages, all of them beside each other, ten times. Notes the times of words and questions.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0; mkdir -p $OUT/times
cargo test --locked -q -p dui --test followed_page --no-run > $OUT/build.log 2>&1 || { tail -30 $OUT/build.log; exit 1; }
for i in 1 2 3 4 5 6 7 8 9 10; do
  mkdir -p $OUT/times/$i; code=0
  XDIAG=$OUT/times/$i/t cargo test --locked -q -p dui --test followed_page > $OUT/run-$i.log 2>&1 || { code=1; bad=1; }
  echo "run $i exit $code: $(grep 'test result' $OUT/run-$i.log)"; grep "\.\.\. FAILED\|--- FAILED\|panicked at" $OUT/run-$i.log | head -8 || true
done
echo "END bad=$bad"; exit $bad
