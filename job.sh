# The held font test 3 times on the code before the fix, then 20 times with it; the old test 20 times with other tests beside it.
set +e; set -uo pipefail
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0; npm ci --no-audit --no-fund > $OUT/npm.log 2>&1; echo "npm $?"
T="cargo test --locked -p dui --test followed_page --"; M=fonts_built_later; bad=0; H=$(git rev-parse HEAD)
build() { cargo test --locked -p dui --test followed_page --no-run > $OUT/build.$1.log 2>&1 || { tail -30 $OUT/build.$1.log; exit 5; }; }
git fetch -q --depth 1 origin 04e8b3f7727c51921d65f952116eab50e7069fc5 || exit 6
git checkout -q FETCH_HEAD -- crates/dui/src || exit 6; echo "product code of main: $(git diff --stat FETCH_HEAD -- crates/dui/src | wc -l) lines differ"; build main
for i in 1 2 3; do timeout 300 $T --exact $M::a_font_that_is_built_while_the_page_opens_to_stay_open_is_shown > $OUT/main.$i.log 2>&1; r=$?; echo "main $i: exit $r"; grep -A2 panicked $OUT/main.$i.log | cut -c1-400; [ $r = 0 ] && bad=$((bad+1)); done
L=; for i in $(seq 6); do (while :; do :; done) & L="$L $!"; done
O=a_font_that_is_built_after_the_map
for i in 1 2 3 4; do timeout 600 $T $M word_while_opening echoes measured_again > $OUT/mainbeside.$i.log 2>&1; echo "main beside $i: old test $(grep -E "^test .*$O.* (ok|FAILED)$" $OUT/mainbeside.$i.log)"; done
kill $L
git checkout -q $H -- crates/dui/src || exit 6; find crates/dui/src -name '*.rs' -exec touch {} +; echo "fix: $(git status --short crates | wc -l) files differ"; build fix
for i in $(seq 20); do timeout 300 $T --exact $M::a_font_that_is_built_while_the_page_opens_to_stay_open_is_shown > $OUT/fix.$i.log 2>&1; r=$?; echo "fix $i: exit $r"; [ $r = 0 ] || { bad=$((bad+1)); grep -A2 panicked $OUT/fix.$i.log | cut -c1-400; }; done
L=; for i in $(seq 6); do (while :; do :; done) & L="$L $!"; done
O=a_font_that_is_built_after_the_map; first=0
for i in $(seq 20); do timeout 600 $T $M word_while_opening echoes measured_again > $OUT/beside.$i.log 2>&1; r=$?; grep -q "$O.* ok$" $OUT/beside.$i.log && first=$((first+1)); echo "beside $i: exit $r $(grep 'test result' $OUT/beside.$i.log)"; [ $r = 0 ] || { grep -A3 panicked $OUT/beside.$i.log | cut -c1-500; }; done
kill $L; echo "old test ok $first of 20; unexpected: $bad"; [ $bad = 0 ] && [ $first = 20 ]
