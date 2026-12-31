# The whole page test program 5 times, as the checks run it.
set +e; set -uo pipefail
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0; npm ci --no-audit --no-fund > $OUT/npm.log 2>&1; bad=0
cargo test --locked -p dui --test followed_page --no-run > $OUT/build.log 2>&1 || { tail -30 $OUT/build.log; exit 5; }
for i in $(seq 5); do timeout 1500 cargo test --locked -p dui --test followed_page > $OUT/whole.$i.log 2>&1; r=$?; echo "whole $i: exit $r $(grep 'test result' $OUT/whole.$i.log)"; [ $r = 0 ] || { bad=$((bad+1)); grep -E "^test .*FAILED$" $OUT/whole.$i.log; grep -A4 panicked $OUT/whole.$i.log | cut -c1-500; }; done
echo "failed: $bad of 5"; [ $bad = 0 ]
