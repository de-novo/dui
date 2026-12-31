# Clippy, style and all Rust tests of the crate dui on main with #3025 to #3028 merged in order.
set -uo pipefail; set +e
export DUI_SKIP_CANVAS=1 CARGO_PROFILE_DEV_DEBUG=0 DUI_CHROMIUM=$(command -v google-chrome); mkdir -p $OUT/logs; bad=0
echo "head $(git rev-parse HEAD)"
rustup update stable --no-self-update >$OUT/logs/rustup 2>&1; rustup default stable >>$OUT/logs/rustup 2>&1; rustc --version; node --version
{ npm ci --no-audit --no-fund && npm ci --no-audit --no-fund --prefix fixtures/large-router; } >$OUT/logs/npm 2>&1 || { tail -30 $OUT/logs/npm; exit 3; }
part() { local n=$1; shift; "$@" >$OUT/logs/$n 2>&1; local r=$?; echo "$n ended with $r"; grep -E '^test result|^test .*FAILED' $OUT/logs/$n | cut -c1-200; [ $r = 0 ] || { bad=1; grep -vE '\.\.\. ok$|Compiling' $OUT/logs/$n | tail -60 | cut -c1-300; }; }
part fmt cargo fmt --all --check
part style npm run check:style
part clippy cargo clippy --locked -p dui --all-targets -- -D warnings
targets=(--bins); for f in crates/dui/tests/*.rs crates/dui/tests/*/main.rs; do n=${f#crates/dui/tests/}; n=${n%/main.rs}; n=${n%.rs}; [ "$n" = browserless_expand_cli ] || targets+=(--test "$n"); done
part tests cargo test --locked -p dui --no-fail-fast "${targets[@]}"
part expand cargo test --locked -p dui --test browserless_expand_cli -- --skip exploration::
part explorations cargo test --locked -p dui --test browserless_expand_cli -- --test-threads=2 exploration::
echo "all parts: $([ $bad = 0 ] && echo passed || echo FAILED)"; exit $bad
