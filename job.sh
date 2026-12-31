# What a draft pull request skips: Clippy and the tests of the command that expands a build.
export DUI_SKIP_CANVAS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 npm_config_fund=false npm_config_audit=false; mkdir -p $OUT/logs; echo "head $(git rev-parse HEAD)"; r=0
npm ci > $OUT/logs/npm.log 2>&1
t(){ n=$1; shift; if "$@" > $OUT/logs/$n.log 2>&1; then echo "$n: passed"; else echo "$n: FAILED"; r=1; fi; grep -E "^error|FAILED|panicked|test result:" -A4 $OUT/logs/$n.log | head -40; date +%T; }
t clippy cargo clippy --locked --workspace --all-targets -- -D warnings
t expand cargo test --locked -p dui --test browserless_expand_cli
exit $r
