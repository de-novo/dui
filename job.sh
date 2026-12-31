# The font tests of an open page 15 times under load, in each of two jobs. The other job runs the whole page test program 5 times.
set +e; set -uo pipefail
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0; npm ci --no-audit --no-fund > $OUT/npm.log 2>&1; bad=0; T="cargo test --locked -p dui --test followed_page --"
cargo test --locked -p dui --test followed_page --no-run > $OUT/build.log 2>&1 || { tail -30 $OUT/build.log; exit 5; }
L=; for i in $(seq 6); do (while :; do :; done) & L="$L $!"; done
for i in $(seq 15); do timeout 900 $T --nocapture fonts_built_later > $OUT/fonts.$i.log 2>&1; r=$?; echo "fonts $i: exit $r $(grep 'test result' $OUT/fonts.$i.log | cut -c1-60) | $(grep 'times more' $OUT/fonts.$i.log)"; [ $r = 0 ] || { bad=$((bad+1)); grep -E -A4 "panicked" $OUT/fonts.$i.log | cut -c1-500; }; done
kill $L; echo "failed: $bad of 15"; [ $bad = 0 ]
