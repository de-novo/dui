set +e -o pipefail
cargo test --locked -p dui --test followed_page --no-run 2>&1 | tail -2
for i in $(seq 12); do echo "round $i"; cargo test --locked -p dui --test followed_page -- at_the_limit echoes:: 2>&1 | grep -E "FAILED|panicked|test result|the loop" -A1 | cut -c1-300; done | tee $OUT/rounds.txt
grep -c "at_the_limit.*FAILED" $OUT/rounds.txt; true
