# The merge of the opening words with main: all followed page tests.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >$OUT/npm.txt 2>&1 || tail -5 $OUT/npm.txt; rustup toolchain install 1.100.1 --profile minimal --target wasm32-unknown-unknown > $OUT/toolchain.txt 2>&1
cargo run --locked -p dui-check --example worker-rules -- --write 2>&1 | tail -2; git status --short | head; cp adapters/browserless-execute/rules/compiled.json $OUT/; git diff > $OUT/generated.diff
set +e
s() { n=$1; shift; "$@" > $OUT/$n.txt 2>&1; echo "== $n ended with $?"; grep -aE "^test result|FAILED|^error|panicked|left:|right:|error TS|✗|has been running" $OUT/$n.txt | cut -c1-300 | head -60; }
s followed cargo test --locked -p dui --test followed_page
for i in 1 2 3; do cargo test --locked -p dui --test followed_page first_picture > $OUT/first$i.txt 2>&1; echo "== first picture $i ended with $?"; grep -aE "^test |^error|panicked|left:|right:" $OUT/first$i.txt | cut -c1-300 | head -40; done
true
