# The tests and lints that a draft skips, then a release build and pictures of public apps. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0
r(){ echo "-- $*"; if cargo test --locked -q "$@" > $OUT/last.log 2>&1; then :; else bad=1; echo "FAILED $*"; fi; cat $OUT/last.log >> $OUT/tests.log; grep "test result\|--- FAILED\|panicked at\|^error" $OUT/last.log | grep -v "ok. 0 p" | tail -30 || true; }
r -p dui --test browserless_expand_cli
r -p dui --test followed_page -- measured_texts first_picture state_that_draws
cargo clippy --locked --workspace --all-targets --keep-going -q -- -D warnings > $OUT/lint.log 2>&1 && echo "LINT 1 OK" || { bad=1; echo "LINT 1 FAILED"; grep -A8 "^error" $OUT/lint.log | head -40; }
cargo clippy --locked -q --workspace -- -D warnings -D clippy::unwrap_used >> $OUT/lint.log 2>&1 && echo "LINT 2 OK" || { bad=1; echo "LINT 2 FAILED"; }
echo "END tests bad=$bad"
unset CARGO_PROFILE_DEV_DEBUG
# Release build of one commit, then pictures of public apps followed from their dev servers. No times.
set +e -uo pipefail; D=$PWD W=$HOME/work; mkdir -p $W $OUT/pic $OUT/bin; export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=$D/target NEXT_TELEMETRY_DISABLED=1
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libvulkan1 fonts-noto-core fonts-noto-color-emoji > $OUT/apt.log 2>&1
npm install --prefix $W/pnpm pnpm@11 > $OUT/pnpm.log 2>&1; export PATH=$W/pnpm/node_modules/.bin:$PATH
get(){ mkdir -p $W/$1; cd $W/$1; git init -q; git fetch -q --depth 1 https://github.com/$2.git $3 && git checkout -q FETCH_HEAD; cd $W/$1/${4:-.}; if [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci --no-audit --no-fund; fi > $OUT/$1.install 2>&1; echo "$1 install $?"; }
( get store shadcnstore/shadcn-dashboard-landing-template 148234476980e909d85cd857f4e25ad3407c01bc
get admin satnaing/shadcn-admin e16c87f213a5ba5e45964e9b67c792105ec74d26
get next arhamkhnz/next-shadcn-admin-dashboard 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637
get memos usememos/memos 953676f08144512d293696ce1828a09d568a6a61 web
get vue Whbbit1999/shadcn-vue-admin 8979c8e0b454b72071dde2d5d304e917ac142234 ) & A=$!
rustup toolchain install 1.100.1 --profile minimal -t wasm32-unknown-unknown > $OUT/rustup.log 2>&1; cd $D; cargo run --locked -q -p dui-check --example worker-rules -- --write; echo "rules $?"; git diff --stat; git diff --binary > $OUT/rules.patch
echo "commit $(git rev-parse HEAD)"; cargo build --release --locked -q -p dui || { echo "BUILD FAILED"; exit 1; }; cargo build --release --locked -q --manifest-path apps/desktop/Cargo.toml || { echo "BUILD FAILED"; exit 1; }
ls -la target/release/dui target/release/dui-desktop || { echo "BUILD FAILED"; exit 1; }; strip -o $OUT/bin/dui target/release/dui; X=$D/target/release/dui; wait $A
P=4900
app(){ n=$1 dir=$2 kind=$3; shift 3; P=$((P+1)); cd $W/$dir; H=$W/home-$n; mkdir -p $H; HOME=$H timeout 900 $X map . > $OUT/$n.map.json 2> $OUT/$n.map.err < /dev/null; echo "== $n map $?"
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
)"; done; done
 for r in "$@"; do n1=$n$(echo $r | tr / _); for s in "1440 920" "390 844"; do w=${s% *} h=${s#* }; timeout 90 google-chrome --headless=new --no-sandbox --hide-scrollbars --force-device-scale-factor=2 --window-size=$w,$h --virtual-time-budget=15000 --screenshot=$OUT/pic/$n1.$w.chrome.png http://localhost:$P$r > $OUT/$n1.chrome.log 2>&1; echo "chrome $n1 $w $?"; done; done
 if [ $n = admin ]; then R=$(python3 -c "import json;print(json.load(open('$OUT/$n.map.json'))['output'])"); HOME=$H $X serve "$R" --port 5999 --server http://localhost:$P > $OUT/serve.log 2>&1 & S=$!; sleep 4; python3 - <<'PY'
import json,time,urllib.parse,urllib.request as q
b='http://127.0.0.1:5999'
try:
    k=json.load(q.urlopen(b+'/archive/runs.json'))[0]['key']; seen=[]; t=time.time(); since=None
    while time.time()-t<100:
        a=dict(run=k,screen='route:/',width=1440,height=920,viewer='m')
        if since is not None: a['since']=since
        d=json.load(q.urlopen(b+'/api/live?'+urllib.parse.urlencode(a),timeout=60)); since=d.get('revision')
        for s in d.get('screens',[]):
            if s['screen']=='route:/':
                v=json.dumps({x:y for x,y in s.items() if x!='picture'})[:900]
                if v not in seen: seen.append(v); print(round(time.time()-t),v)
except Exception as e: print('LIVE',repr(e))
PY
 kill $S; fi
 kill -TERM -- -$V; sleep 1; }
app store store next / /analytics
app admin admin vite / /settings
app next next next /dashboard/default
( cd $OUT/pic; sha256sum *.png ); echo "END bad=$bad"; exit $bad
