# The font tests without the fix, then with it, alone and in the whole program under load.
set +e; set -uo pipefail
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0; npm ci --no-audit --no-fund > $OUT/npm.log 2>&1; echo "npm $?"
F=crates/dui/src/browserless_expand/prepare/follow.rs; T="cargo test --locked -p dui --test followed_page --"; N=a_font_that_is_built; bad=0
cp $F $OUT/fixed.rs; git fetch -q --depth 1 origin 04e8b3f7727c51921d65f952116eab50e7069fc5 && git show FETCH_HEAD:$F > $F || exit 6
cargo test --locked -p dui --test followed_page --no-run > $OUT/build0.log 2>&1 || { tail -30 $OUT/build0.log; exit 5; }
for i in 1 2 3 4 5; do timeout 300 $T fonts_built_later::a_font_that_is_built_while > $OUT/without.$i.log 2>&1; r=$?; echo "without the fix $i: exit $r"; grep -A3 panicked $OUT/without.$i.log | cut -c1-400; [ $r = 0 ] && bad=$((bad+1)); done
cp $OUT/fixed.rs $F
cargo test --locked -p dui --test followed_page --no-run > $OUT/build1.log 2>&1 || { tail -30 $OUT/build1.log; exit 5; }
for i in $(seq 10); do timeout 300 $T fonts_built_later::$N > $OUT/with.$i.log 2>&1; r=$?; echo "with the fix $i: exit $r"; [ $r = 0 ] || { bad=$((bad+1)); grep -A3 panicked $OUT/with.$i.log | cut -c1-400; }; done
L=; for i in $(seq 6); do (while :; do :; done) & L="$L $!"; done
for i in 1 2 3; do timeout 1200 $T > $OUT/whole.$i.log 2>&1; r=$?; echo "whole under load $i: exit $r $(grep 'test result' $OUT/whole.$i.log)"; [ $r = 0 ] || { bad=$((bad+1)); grep -A4 panicked $OUT/whole.$i.log | cut -c1-600; }; done
kill $L; echo "unexpected: $bad"; [ $bad = 0 ]
