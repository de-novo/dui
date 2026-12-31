cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD | tee "$OUT/commit"
rustup update stable --no-self-update >"$OUT/rust.txt" 2>&1; rustup default stable >>"$OUT/rust.txt" 2>&1; rustup target add wasm32-unknown-unknown >>"$OUT/rust.txt" 2>&1
npm ci --no-audit --no-fund >"$OUT/npm.txt" 2>&1 || tail -5 "$OUT/npm.txt"
cargo run --locked -p dui-check --example worker-rules -- --write 2>&1 | tail -1
cargo build --release --locked -p dui 2>&1 | grep -A12 '^error\|Finished' | head -40
cp target/release/dui "$OUT/dui"
cargo test --locked -p dui --test followed_page trial_clock_report -- --nocapture >"$OUT/clock.txt" 2>&1; grep -aE "CLOCK|panicked|^error|test result" -A2 "$OUT/clock.txt" | head -80
cargo test --locked -p dui --test followed_page next_client >"$OUT/next.txt" 2>&1; grep -aE "^test |panicked" "$OUT/next.txt"
