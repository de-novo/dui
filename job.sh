# The native-map checks of style-native, with Clippy and the style check, on this head.
set -uo pipefail; set +e
export CARGO_PROFILE_DEV_DEBUG=0; mkdir -p $OUT/logs; bad=0
echo "head $(git rev-parse HEAD)"
{ rustup update stable --no-self-update; rustup default stable; rustup target add wasm32-unknown-unknown; } >$OUT/logs/rustup 2>&1; rustc --version; node --version
npm ci --no-audit --no-fund >$OUT/logs/npm 2>&1 || { tail -30 $OUT/logs/npm; exit 3; }
part() { local n=$1; shift; "$@" >$OUT/logs/$n 2>&1; local r=$?; echo "$n ended with $r"; grep -E '^test result|^test .*FAILED' $OUT/logs/$n | cut -c1-200; [ $r = 0 ] || { bad=1; grep -vE '\.\.\. ok$|Compiling' $OUT/logs/$n | tail -60 | cut -c1-300; }; }
part fmt cargo fmt --all --check
part style npm run check:style
part build npm run build:native-map
for e in look-tools apple-looks gtk-looks android-looks; do part $e cargo test --locked -p dui-native-map --example $e; done
part native-map-tools cargo test --locked -p dui-native-map --example native-map-tools -- --test-threads=2
part borrowed cargo test --locked -p dui-check borrowed_controls
part clippy cargo clippy --locked -p dui-native-map --all-targets -- -D warnings
part clippy-tests cargo clippy --locked -p dui-native-map --example native-map-tools --profile test -- -D warnings
echo "all parts: $([ $bad = 0 ] && echo passed || echo FAILED)"; exit $bad
