# The browser viewer of this commit.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >"$OUT/npm.txt" 2>&1 || tail -5 "$OUT/npm.txt"
rustup target add wasm32-unknown-unknown > $OUT/target.txt 2>&1
d=$(mktemp -d); curl --fail -sSL --retry 3 https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz -o $d/t.tgz
echo "26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  $d/t.tgz" | sha256sum -c - || exit 1
tar -xzf $d/t.tgz -C $d trunk; export PATH=$d:$PATH DUI_GPUI_WEB_DIR=$PWD/adapters/render-gpui/target/web
cargo run --locked -p dui-check -- gpui-web-build --viewer 2>&1 | tail -5; exit_code=${PIPESTATUS[0]}
cp -r adapters/render-gpui/target/web "$OUT/web"; ls "$OUT/web"; exit $exit_code
