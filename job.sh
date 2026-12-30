sudo apt-get update >/dev/null; sudo apt-get install -y --no-install-recommends fonts-dejavu-core fonts-liberation >/dev/null
code=0
cargo test --locked -p dui --test browserless_expand_cli -- --skip exploration:: 2>&1 | tee "$OUT/expand.txt" | grep -E "FAILED|panicked|test result|^error" || true
cargo test --locked -p dui --test browserless_expand_cli -- --test-threads=2 exploration:: 2>&1 | tee "$OUT/explore.txt" | grep -E "FAILED|panicked|test result|^error" || true
for f in expand explore; do grep -q "test result: ok" "$OUT/$f.txt" || code=1; done
exit $code
