# A release build, and beside it nothing else.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >"$OUT/npm.txt" 2>&1 || tail -5 "$OUT/npm.txt"
cargo build --release --locked -p dui 2>&1 | grep -A12 '^error\|Finished' | head -60
cp target/release/dui "$OUT/dui"
