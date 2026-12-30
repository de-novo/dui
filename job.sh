# Tests of one change, then release builds of it and of its base, pictures of one public app from both, and Chrome's.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0
r(){ echo "-- $*"; if cargo test --locked -q "$@" > $OUT/last.log 2>&1; then :; else bad=1; echo "FAILED $*"; fi; cat $OUT/last.log >> $OUT/tests.log; grep "test result\|--- FAILED\|panicked at\|^error" $OUT/last.log | grep -v "ok. 0 p" | tail -30 || true; }
r -p dui-layout; r -p dui-layout-reads; r -p dui-expand; r -p dui-render-browserless; r -p dui --test browserless_expand_cli
cargo clippy --locked --workspace --all-targets --keep-going -q -- -D warnings > $OUT/lint.log 2>&1 && echo "LINT 1 OK" || { bad=1; echo "LINT 1 FAILED"; grep -A8 "^error" $OUT/lint.log | head -40; }
cargo clippy --locked -q --workspace -- -D warnings -D clippy::unwrap_used >> $OUT/lint.log 2>&1 && echo "LINT 2 OK" || { bad=1; echo "LINT 2 FAILED"; }
echo "END tests bad=$bad"; unset CARGO_PROFILE_DEV_DEBUG
set +e -uo pipefail; D=$PWD W=$HOME/work; mkdir -p $W $OUT/pic $OUT/bin; export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=$D/target NEXT_TELEMETRY_DISABLED=1
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libvulkan1 fonts-noto-core fonts-noto-color-emoji > $OUT/apt.log 2>&1
npm install --prefix $W/pnpm pnpm@11 > $OUT/pnpm.log 2>&1; export PATH=$W/pnpm/node_modules/.bin:$PATH
get(){ mkdir -p $W/$1; cd $W/$1; git init -q; git fetch -q --depth 1 https://github.com/$2.git $3 && git checkout -q FETCH_HEAD; cd $W/$1/${4:-.}; if [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci --no-audit --no-fund; fi > $OUT/$1.install 2>&1; echo "$1 install $?"; }
( get store shadcnstore/shadcn-dashboard-landing-template 148234476980e909d85cd857f4e25ad3407c01bc
) & A=$!
cd $D
B=1f720600f67cbaa96714b9e7912264d43302d154; git fetch -q --depth 1 origin $B; build(){ cargo build --release --locked -q -p dui && cargo build --release --locked -q --manifest-path apps/desktop/Cargo.toml || { echo "BUILD FAILED $1"; exit 1; }; mkdir -p $W/$1; cp target/release/dui target/release/dui-desktop $W/$1/; strip -o $OUT/bin/dui-$1 target/release/dui; }
build new; git checkout -q -f $B && git log -1 --oneline && build main; wait $A
P=4900
app(){ n=$1 dir=$2 kind=$3; X=$W/$n/dui; shift 3; P=$((P+1)); cd $W/$dir; H=$W/home-$n; mkdir -p $H; HOME=$H timeout 900 $X map . > $OUT/$n.map.json 2> $OUT/$n.map.err < /dev/null; echo "== $n map $?"
 if [ $kind = next ]; then setsid node_modules/.bin/next dev -p $P -H localhost > $OUT/$n.dev 2>&1 < /dev/null & else BROWSER=none setsid node node_modules/vite/bin/vite.js --port $P --strictPort --host localhost > $OUT/$n.dev 2>&1 < /dev/null & fi; V=$!
 for i in $(seq 120); do curl -s -m 60 -o /dev/null http://localhost:$P/ && break; sleep 1; done
 for r in "$@"; do curl -s -m 120 -o /dev/null http://localhost:$P$r; for s in "1440 920" "390 844"; do w=${s% *} h=${s#* }; o=$OUT/pic/$n$(echo $r | tr / _).$w
  for try in 1 2; do rm -rf $H/.dui/cache; HOME=$H timeout 200 $X desktop --home $H/.dui --server http://localhost:$P --screen $r --snapshot-pictures 1 --view detail --full-1x --card-width $w --width $((w+(w>1000?664:118))) --height $((h+240)) --snapshot-out $o.png > $o.json 2>&1 < /dev/null; c=$?; [ $c = 0 ] && break; done
  echo "$n $r $w exit $c try $try $(python3 - $o.json <<'PY'
import json,sys
t=open(sys.argv[1]).read()
try:
    d=json.loads(t[t.index('{'):]); p=d['pictures'][0]; print(json.dumps(p.get('liveCard'))[:300],'| partial' if '"partial": true' in json.dumps(p) else '| final')
except Exception as e: print('NO REPORT',t[-300:].replace('\n',' '))
PY
)"; done; done; kill -TERM -- -$V; sleep 1; }
R="/chat / /analytics /mail /tasks /users /calendar /settings/profile"
app new store next $R
app main store next $R
cd $W/store; setsid node_modules/.bin/next dev -p 4990 -H localhost > $OUT/chrome.dev 2>&1 < /dev/null & V=$!
for i in $(seq 60); do curl -s -m 60 -o /dev/null http://localhost:4990/chat && break; sleep 1; done
for s in "1440 920" "390 844"; do w=${s% *} h=${s#* }; timeout 90 google-chrome --headless=new --no-sandbox --hide-scrollbars --force-device-scale-factor=2 --window-size=$w,$h --virtual-time-budget=15000 --screenshot=$OUT/pic/chrome_chat.$w.png http://localhost:4990/chat > $OUT/chrome.log 2>&1; echo "chrome $w $?"; done; kill -TERM -- -$V
( cd $OUT/pic; sha256sum *.png ); echo "END bad=$bad"; exit $bad
