# The Clippy steps of style-lints in their order, each with its seconds, then the new step with one unused function added: it must fail.
set -uo pipefail; set +e
echo "head $(git rev-parse HEAD)"; export CARGO_PROFILE_DEV_DEBUG=0 RUSTUP_TOOLCHAIN=1.101.0; mkdir -p $OUT/logs; bad=0
npm ci --no-audit --no-fund >$OUT/logs/npm 2>&1 || exit 3
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --component clippy >$OUT/logs/rustup 2>&1
part() { local n=$1 t=$SECONDS; shift; "$@" >$OUT/logs/$n 2>&1; local r=$?; echo "$n ended with $r after $((SECONDS-t)) s"; [ $r = 0 ] || { bad=1; tail -30 $OUT/logs/$n | cut -c1-300; }; }
new=(cargo clippy --locked -p dui-native-map --example native-map-tools --profile test -- -D warnings)
part product cargo clippy --locked --workspace -- -D warnings -D clippy::unwrap_used
part all-targets cargo clippy --locked --workspace --all-targets -- -D warnings
part new-step "${new[@]}"
f=crates/dui-native-map/examples/bridge/plain/steps.rs
printf '\nfn nobody_calls_this() {}\n' >>$f
"${new[@]}" >$OUT/logs/broken 2>&1; r=$?
echo "with an unused function in $f the new step ended with $r"; grep -m2 nobody $OUT/logs/broken; [ $r != 0 ] || bad=1
echo "all parts: $([ $bad = 0 ] && echo passed || echo FAILED)"; exit $bad
