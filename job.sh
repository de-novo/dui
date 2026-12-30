set -u
cargo test --locked -p dui --test followed_page --no-run || exit 1
bad=0
for n in 1 2 3 4 5 6 7 8; do
  cargo test --locked -p dui --test followed_page -- echoes:: 2>&1 | grep -E 'test echoes|test result|panicked|echoes.rs' || true
done | tee "$OUT/rest.txt"
grep -c 'FAILED' "$OUT/rest.txt" && bad=1
exit $bad
