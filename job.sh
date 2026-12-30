# The merge of the opening words with main: unit tests and Clippy.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >$OUT/npm.txt 2>&1 || tail -5 $OUT/npm.txt; rustup toolchain install 1.100.1 --profile minimal --target wasm32-unknown-unknown > $OUT/toolchain.txt 2>&1
cargo run --locked -p dui-check --example worker-rules -- --write 2>&1 | tail -2; git status --short | head; cp adapters/browserless-execute/rules/compiled.json $OUT/; git diff > $OUT/generated.diff
set +e
s() { n=$1; shift; "$@" > $OUT/$n.txt 2>&1; echo "== $n ended with $?"; grep -aE "^test result|FAILED|^error|panicked|left:|right:|error TS|✗|has been running" $OUT/$n.txt | cut -c1-300 | head -60; }
s unit cargo test --locked -p dui --bin dui
s clippy cargo clippy --locked -p dui -p dui-render-browserless --all-targets -- -D warnings
s fmt cargo fmt --all --check
s empty cargo test --locked -p dui-render-browserless later_words
s empty2 cargo test --locked -p dui-render-browserless waits_for_its_server
echo "Counter-check: every page waits as an empty one does. The first of these must fail."
sed -i '/^    showsNothing() &&$/d' adapters/browserless-execute/run/follow.mts; git diff --stat -- adapters/browserless-execute/run
cargo run --locked -p dui-check --example worker-rules -- --write 2>&1 | tail -1
s all-wait cargo test --locked -p dui-render-browserless later_words
git checkout -q -- adapters/browserless-execute/run
true
