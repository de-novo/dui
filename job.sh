set +e -o pipefail
cargo test --locked -p dui --test followed_page 2>&1 | grep -E -A9 "^error|^test |^failures|panicked|test result" | cut -c1-500 | head -600 | tee $OUT/log.txt
grep -q "test result: ok" $OUT/log.txt
