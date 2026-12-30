set -uo pipefail; mkdir -p "$OUT"
new=$(git rev-parse HEAD)
t=$(mktemp -d); (cd "$t" && curl --fail --silent --show-error --location --retry 3 https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz -o trunk.tar.gz && echo '26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  trunk.tar.gz' | sha256sum -c - && tar -xzf trunk.tar.gz trunk) || exit 1
export PATH="$t:$PATH"
cargo run --locked -p dui-check -- gpui-web-build --viewer > "$OUT/web.txt" 2>&1; tail -n 4 "$OUT/web.txt"
cp -r adapters/render-gpui/target/web "$OUT/web" || exit 1
