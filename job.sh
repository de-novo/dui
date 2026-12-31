# Tests of the mark for a missing API, before and after, and what a draft pull request skips.
export DUI_SKIP_CANVAS=1 CARGO_PROFILE_DEV_DEBUG=0 npm_config_fund=false npm_config_audit=false; R=$PWD; mkdir -p $OUT/logs; echo "head $(git rev-parse HEAD)"; r=0
npm ci > $OUT/logs/npm.log 2>&1; git fetch -q --unshallow origin 2>/dev/null || true; git worktree add -q $HOME/red a5a4692d8a1a3e6ee06cd9d3893d3245ddefc6f5; ln -s $R/node_modules $HOME/red/node_modules
t(){ n=$1; shift; if "$@" > $OUT/logs/$n.log 2>&1; then echo "$n: passed"; else echo "$n: FAILED"; [ $n = red ] || r=1; fi; grep -E "^error|FAILED|panicked|test result: .* [1-9][0-9]* (passed|failed)" -A4 $OUT/logs/$n.log | head -40; date +%T; }
(cd $HOME/red; t red cargo test --locked -p dui-render-browserless --lib --target-dir $HOME/tr missing_); rm -rf $HOME/tr
t browserless cargo test --locked -p dui-render-browserless --no-fail-fast
t core cargo test --locked -p dui-core
t dui cargo test --locked -p dui --no-fail-fast
t rules cargo run --locked -p dui-check --example worker-rules
t example cargo test --locked -p dui-check --example rust-dom
t clippy cargo clippy --locked --workspace --all-targets -- -D warnings
npm ci --prefix fixtures/large-router > $OUT/logs/lr.log 2>&1; npm run build --prefix fixtures/large-router >> $OUT/logs/lr.log 2>&1
t compare cargo run --locked -p dui-check --example rust-dom -- compare fixtures/large-router/dist; tail -n 3 $OUT/logs/compare.log
DUI_RUST_DOM=1 t rust cargo test --locked -p dui-render-browserless --lib missing_
exit $r
