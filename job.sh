set -e
cargo run --locked -q -p dui-check -- column --write
cargo run --locked -q -p dui-check -- column-docs
cargo run --locked -q -p dui-check -- matrix
git diff --stat | tee "$OUT/stat.txt"
git diff --binary > "$OUT/generated.patch"
test ! -s "$OUT/generated.patch"
