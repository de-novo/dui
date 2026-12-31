cd "$GITHUB_WORKSPACE" 2>/dev/null || true; set +e +o pipefail; bad=0
git fetch -q --depth 1 origin 6aa18610bd1460219cd13d52a281457a86125dd3 && git checkout -q --detach 6aa18610bd1460219cd13d52a281457a86125dd3 || exit 1
[ "$(git rev-parse HEAD | tee "$OUT/commit")" = 6aa18610bd1460219cd13d52a281457a86125dd3 ] || exit 1; cat "$OUT/commit"
rustup update stable --no-self-update >"$OUT/rust.txt" 2>&1; rustup default stable >>"$OUT/rust.txt" 2>&1; rustup target add wasm32-unknown-unknown >>"$OUT/rust.txt" 2>&1
npm ci --no-audit --no-fund >"$OUT/npm.txt" 2>&1 || { tail -5 "$OUT/npm.txt"; exit 1; }
cargo run --locked -p dui-check --example worker-rules -- --write 2>&1 | tail -1
# check NAME COMMAND...: the exit code counts, and so does a run without any test
check(){ n=$1; shift; "$@" >"$OUT/$n.txt" 2>&1; c=$?; [ $c = 0 ] || bad=1; echo "$n exit $c $(date +%T)"; grep -aE '^test result|FAILED|panicked|^error' -A6 "$OUT/$n.txt" | cut -c1-500 | head -50; }
check pages cargo test --locked -p dui --test followed_page
for i in 1 2 3; do check next-$i cargo test --locked -p dui --test followed_page next_client; done
check units cargo test --locked -p dui --bin dui -- replay_tests served_words viewer::live loaded_fonts
check clippy cargo clippy --locked -p dui --all-targets -- -D warnings
check release cargo build --release --locked -p dui; cp target/release/dui "$OUT/dui"
d=$(mktemp -d); curl --fail -sSL --retry 3 https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz -o $d/t.tgz
echo "26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  $d/t.tgz" | sha256sum -c - || exit 1
tar -xzf $d/t.tgz -C $d trunk; export PATH=$d:$PATH DUI_GPUI_WEB_DIR=$PWD/adapters/render-gpui/target/web
check web cargo run --locked -p dui-check -- gpui-web-build --viewer; cp -r adapters/render-gpui/target/web "$OUT/web"
exit $bad
