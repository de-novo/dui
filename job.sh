set +e -o pipefail
bad=0
cargo clippy --locked -p dui --all-targets -- -D warnings 2>&1 | tail -60 | cut -c1-300 | tee $OUT/clippy.txt || bad=1
cargo test --locked -p dui --bin dui -- viewer:: silent_save served_ 2>&1 | grep -E -A9 "^error|FAILED|panicked|test result" | head -80 | tee $OUT/units.txt; grep -q "test result: ok" $OUT/units.txt || bad=1
cargo fmt --all --check || bad=1
exit $bad
