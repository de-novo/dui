# One test that failed once: alone 20 times, then the whole test program 5 times under load.
set +e; set -uo pipefail
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0; npm ci --no-audit --no-fund > $OUT/npm.log 2>&1; echo "npm $?"
cargo test --locked -p dui --test followed_page --no-run > $OUT/build.log 2>&1; r=$?; tail -2 $OUT/build.log; [ $r = 0 ] || exit 5
T="cargo test --locked -p dui --test followed_page --"; bad=0
for i in $(seq 20); do timeout 300 $T --exact fonts_built_later::a_font_that_is_built_after_the_map_is_measured_and_given_to_the_viewers > $OUT/alone.$i.log 2>&1 && echo "alone $i ok $(grep -o 'finished in .*' $OUT/alone.$i.log)" || { bad=$((bad+1)); echo "alone $i FAILED"; grep -A4 panicked $OUT/alone.$i.log | cut -c1-600; }; done
for i in $(seq 6); do (while :; do :; done) & L="${L:-} $!"; done
for i in $(seq 5); do timeout 900 $T > $OUT/whole.$i.log 2>&1 && echo "whole $i ok $(grep -o 'finished in .*' $OUT/whole.$i.log)" || { bad=$((bad+1)); echo "whole $i FAILED"; grep -E 'FAILED|test result' $OUT/whole.$i.log; grep -A4 panicked $OUT/whole.$i.log | cut -c1-600; }; done
kill $L; echo "failed runs: $bad"; exit 0
