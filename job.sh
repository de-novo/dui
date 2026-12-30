set -e
npm run support:matrix -- --check
npm run check:column
npm run docs:column -- --check
cargo run --locked -q -p dui-check -- column --write
cargo run --locked -q -p dui-check -- column-docs
cargo run --locked -q -p dui-check -- matrix
git status --short | tee "$OUT/stat.txt"
git diff --binary > "$OUT/generated.patch"
test ! -s "$OUT/generated.patch"
echo "all current" >> "$OUT/stat.txt"
