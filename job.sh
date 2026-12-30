# The tests of the fresh load and of the observed sizes, ten times each, two of each beside each other.
set -uo pipefail; mkdir -p "$OUT"
cargo test --locked -p dui --test followed_page --no-run 2>&1 | tee "$OUT/build.txt" | tail -n 2
B=$(sed -n 's/.*(\(.*followed_page-[0-9a-f]*\)).*/\1/p' "$OUT/build.txt"); B=$(realpath "$B") || exit 1
for r in 1 2 3 4 5; do for k in 1 2; do
  (cd crates/dui; "$B" fresh_load > "$OUT/fresh-$r-$k.txt" 2>&1) & (cd crates/dui; "$B" resized > "$OUT/sizes-$r-$k.txt" 2>&1) &
done; wait; done
f=$(cat "$OUT"/fresh-*.txt | grep -c '^test result: ok'); s=$(cat "$OUT"/sizes-*.txt | grep -c '^test result: ok')
echo "fresh $f of 10, sizes $s of 10" | tee "$OUT/sum.txt"; grep -hE "FAILED|panicked" -A2 "$OUT"/*-?-?.txt | cut -c1-500 | sort | uniq -c | head -40 | tee -a "$OUT/sum.txt"
[ "$f" = 10 ] && [ "$s" = 10 ]
