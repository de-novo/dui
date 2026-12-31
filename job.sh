# The tests of the notice about unproven sizes, and which size is unproven on one page.
R=$PWD; W=$HOME/w; mkdir -p $W $OUT; bad=0
sudo apt-get install -y -q --no-install-recommends pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 > $OUT/apt.log 2>&1
step(){ n=$1; shift; "$@" > $OUT/$n.log 2>&1; c=$?; echo "RESULT $n $c"; grep -E "^test result|FAILED|panicked|^error" $OUT/$n.log | head -n 12; [ $c = 0 ] || bad=1; }
set +e
step build cargo build --release --locked -p dui --bin dui
( export npm_config_fund=false npm_config_audit=false ASTRO_TELEMETRY_DISABLED=1; mkdir $W/app; cd $W/app; git init -q; git fetch -q --depth=1 https://github.com/onwidget/astrowind.git 14e1a691f80548dcc36370847b1a02c0d0b12821 && git checkout -q -f FETCH_HEAD && npm ci --ignore-scripts && npx astro build ) > $OUT/app.log 2>&1
cd $W; B=$R/target/release/dui; ( cd app; $B map . ) > map.json 2> $OUT/map.err; M=$(python3 -I -c 'import json;print(json.load(open("map.json"))["output"])')
C=$(python3 -I - $M <<'P'
import json,sys
m=json.load(open(sys.argv[1]+'/source-model.json')); m=m.get('model',m); ids=[c['id'] for c in m['components']]
print(ids[:40],file=sys.stderr)
print(next(i for i in ids if i.startswith(('index.html#','dist/index.html#'))))
P
); echo "component $C"
for s in "1440 920" "390 844"; do set -- $s; $B expand $M/source-model.json --component "$C" --width $1 --height $2 --out out-$1.json --execute --execute-root app/dist --execution-report rep-$1.json 2>&1 | cut -c1-400; cp rep-$1.json out-$1.json $OUT/; done
cd $R
step notice cargo test --locked -p dui --test browserless_expand_cli unproven_sizes
step unit cargo test --locked -p dui --bin dui browserless_expand::
step viewer cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml caption
step desktop cargo check --locked --manifest-path apps/desktop/Cargo.toml --all-targets
step clippy cargo clippy --locked -p dui --all-targets -- -D warnings
step viewer-clippy cargo clippy --locked --manifest-path adapters/render-gpui/Cargo.toml --all-targets -- -D warnings
exit $bad
