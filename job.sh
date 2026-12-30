set -uo pipefail; mkdir -p "$OUT"; code=0
cargo test --locked -p dui --test followed_page --no-run > "$OUT/build.txt" 2>&1 || { grep -E '^error' -A12 "$OUT/build.txt" | head -150; exit 1; }
cargo test --locked -p dui --test followed_page > "$OUT/pages.txt" 2>&1 || code=1
grep -E '^test result|FAILED|panicked' -A3 "$OUT/pages.txt" | cut -c1-900 | head -80
for r in 1 2 3 4 5; do cargo test --locked -p dui --test followed_page request_ids 2>&1 | grep -E '^test result|FAILED|panicked' -A2 | cut -c1-600; done
echo "== without the fix"
git fetch -q --depth 1 origin 44e46d505cefb76c6c8a6b761ace6cb4a0fdcd42; git checkout -q FETCH_HEAD -- crates/dui/src
cargo test --locked -p dui --test followed_page request_ids 2>&1 | grep -E '^test |FAILED|panicked|^error' -A2 | cut -c1-400
exit $code
