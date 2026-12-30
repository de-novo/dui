# The tests of the font change, and its new test on the code without the change.
set +e -uo pipefail
export CARGO_PROFILE_DEV_DEBUG=0; code=0; note(){ echo "RESULT $1: $2"; [ "$2" = 0 ] || code=1; }
npm ci --no-audit --no-fund > $OUT/npm.log 2>&1; note npm $?
cargo test --locked -p dui --test followed_page fonts_built_later -- --nocapture > $OUT/new.log 2>&1; r=$?; grep -E '^error|^test |panicked|without |assert|-->' $OUT/new.log | head -40; note "new test" $r
[ $r = 0 ] || tail -60 $OUT/new.log
cargo test --locked -p dui --bins > $OUT/bins.log 2>&1; note "unit tests" $?; grep -E '^test result|FAILED|panicked' $OUT/bins.log
cargo test --locked -p dui --test followed_page > $OUT/followed.log 2>&1; note "followed pages" $?; grep -E '^test result|FAILED|panicked' $OUT/followed.log
cargo clippy --locked -p dui --all-targets -- -D warnings > $OUT/clippy.log 2>&1; note clippy $?; grep -E '^(error|warning)|-->' $OUT/clippy.log | head -20
cargo fmt --all --check > $OUT/fmt.log 2>&1; echo "fmt $?"; grep '^Diff in' $OUT/fmt.log | head
git fetch -q --depth 1 origin a504717120ef14e2d1f57516470ce868c8d7d911 && git checkout -q a504717120ef14e2d1f57516470ce868c8d7d911 -- crates/dui/src && cargo test --locked -p dui --test followed_page fonts_built_later -- --nocapture > $OUT/without.log 2>&1; r=$?; grep -E '^error|^test |panicked|without |-->' $OUT/without.log | head; [ $r != 0 ] && grep -q 'test result: FAILED' $OUT/without.log; note "the new test fails without the change" $?
exit $code
