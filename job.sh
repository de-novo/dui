# A release build with the worker rules of this commit, and beside it nothing else.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >"$OUT/npm.txt" 2>&1 || tail -5 "$OUT/npm.txt"
rustup toolchain install 1.100.1 --profile minimal --target wasm32-unknown-unknown > $OUT/toolchain.txt 2>&1
cargo run --locked -p dui-check --example worker-rules -- --write 2>&1 | tail -2; git status --short | head
sha256sum adapters/browserless-execute/rules/compiled.json
cargo build --release --locked -p dui 2>&1 | grep -A12 '^error\|Finished' | head -60
cp target/release/dui "$OUT/dui"
