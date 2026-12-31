set +e -o pipefail
cargo clippy --locked -p dui -p dui-loopback --all-targets -- -D warnings 2>&1 | tail -30 | tee $OUT/clippy.txt; a=${PIPESTATUS[0]}
cargo test --locked -p dui --bin dui -- viewer:: served_ 2>&1 | grep -E "FAILED|panicked|test result|^error" -A6 | tee $OUT/unit.txt; b=${PIPESTATUS[0]}
echo "clippy $a units $b" | tee $OUT/log.txt; [ $a$b = 00 ]
