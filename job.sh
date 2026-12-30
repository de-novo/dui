cargo run --locked -q -p dui-check -- column --write 2>&1 | tee "$OUT/column.txt"
cargo run --locked -q -p dui-check -- column-docs 2>&1 | tee "$OUT/docs.txt"
cargo run --locked -q -p dui-check -- matrix 2>&1 | tail -3 | tee "$OUT/matrix.txt"
git diff > "$OUT/second.patch"; git diff --stat | tee "$OUT/diff.txt"
code=0; [ -s "$OUT/second.patch" ] && code=1
cargo test --locked -p dui-check --bins --tests --examples 2>&1 | tee "$OUT/check.txt" | grep -E "FAILED|panicked|test result|^error" || true
grep -q "test result: ok" "$OUT/check.txt"; grep -qE "FAILED|^error" "$OUT/check.txt" && code=1
exit $code
