# What a draft pull request skips, on the head of the stack: Clippy and the tests of the command that expands a build.
export DUI_SKIP_CANVAS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 npm_config_fund=false npm_config_audit=false; mkdir -p $OUT/logs; r=0
git fetch -q --depth 1 origin f9b52ed427231699a1d9f4788711754bd2d4f3e5; git checkout -q FETCH_HEAD; echo "head $(git rev-parse HEAD)"
npm ci > $OUT/logs/npm.log 2>&1
t(){ n=$1; shift; if "$@" > $OUT/logs/$n.log 2>&1; then echo "$n: passed"; else echo "$n: FAILED"; r=1; fi; grep -E "^error|FAILED|panicked|test result:" -A4 $OUT/logs/$n.log | head -40 || true; date +%T; }
t clippy cargo clippy --locked --workspace --all-targets -- -D warnings
t expand cargo test --locked -p dui --test browserless_expand_cli
# The stops of the page tests that are on the list of failing ones, for the design of workers and frames.
DUI_RUST_DOM=1 timeout 15m cargo test --locked -p dui-render-browserless --no-fail-fast > $OUT/logs/pages.log 2>&1 || true; date +%T
exit $r
