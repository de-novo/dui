# All tests of one crate that a draft skips, both lints, a release build, and which cards of two public apps have a picture whose sizes did not agree. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0; mkdir -p $OUT/bin; D=$PWD
r(){ echo "-- $*"; if cargo test --locked -q "$@" > $OUT/last.log 2>&1; then :; else bad=1; echo "FAILED $*"; fi; cat $OUT/last.log >> $OUT/tests.log; grep "test result\|--- FAILED\|panicked at\|^error" $OUT/last.log | grep -v "ok. 0 p" | tail -30 || true; }
r -p dui --bin dui; r -p dui --test followed_page; r -p dui --test browserless_expand_cli
cargo clippy --locked --workspace --all-targets --keep-going -q -- -D warnings > $OUT/lint.log 2>&1 && echo "LINT 1 OK" || { bad=1; echo "LINT 1 FAILED"; grep -A8 "^error" $OUT/lint.log | head -40; }
cargo clippy --locked -q --workspace -- -D warnings -D clippy::unwrap_used >> $OUT/lint.log 2>&1 && echo "LINT 2 OK" || { bad=1; echo "LINT 2 FAILED"; }
echo "END tests bad=$bad"; unset CARGO_PROFILE_DEV_DEBUG; export CARGO_PROFILE_RELEASE_DEBUG=0
cargo build --release --locked -q -p dui || { echo "BUILD FAILED"; exit 1; }; strip -o $OUT/bin/dui target/release/dui; X=$D/target/release/dui
set +e; W=$HOME/work; mkdir -p $W/web; echo x > $W/web/index.html; echo x > $W/web/x.wasm; export DUI_GPUI_WEB_DIR=$W/web NEXT_TELEMETRY_DISABLED=1 BROWSER=none
npm install --prefix $W/pnpm pnpm@11 > $OUT/pnpm.log 2>&1; export PATH=$W/pnpm/node_modules/.bin:$PATH
get(){ mkdir -p $W/$1; cd $W/$1; git init -q; git fetch -q --depth 1 https://github.com/$2.git $3 && git checkout -q FETCH_HEAD; cd $W/$1/${4:-.}; if [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci --no-audit --no-fund; fi > $OUT/$1.install 2>&1; echo "$1 install $?"; }
get store shadcnstore/shadcn-dashboard-landing-template 148234476980e909d85cd857f4e25ad3407c01bc
get next arhamkhnz/next-shadcn-admin-dashboard 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637
cat > $W/count.py <<'P'
import json,sys,time,urllib.request,urllib.parse
port,app,out,shown,limit=sys.argv[1:6]; B=f'http://127.0.0.1:{port}'
get=lambda p:json.load(urllib.request.urlopen(B+p,timeout=90))
run=get('/archive/runs.json')[0]['key']; known={}; rev=None; t=last=time.time()
while time.time()-t<float(limit) and time.time()-last<180:
    a=get('/api/live?'+(f'since={rev}&' if rev is not None else '')+f'run={run}&width=1440&height=920&screen={urllib.parse.quote(shown,safe="")}'); rev=a['revision']
    for s in a['screens']: known[s['screen']]=s; last=time.time()
    if known and all(s['condition']!='loading' for s in known.values()): break
n={}
for name,s in sorted(known.items()):
    ti=(s.get('picture') or {}).get('times') or {}; no=ti.get('layoutAgrees') is False
    k='current' if s['condition']=='current' else 'NOT FINAL' if no else s['condition']; n[k]=n.get(k,0)+1
    if k!='current' or no: print(app,name,s['condition'],'agrees',ti.get('layoutAgrees'),'picture',bool(s.get('picture')),'|',(s.get('reason') or '').replace('\n',' / ')[:260])
print('COUNT',app,len(known),n); json.dump(known,open(out,'w'))
P
P=4900
app(){ n=$1 dir=$2 shown=$3; P=$((P+2)); cd $W/$dir; H=$W/home-$n; mkdir -p $H; HOME=$H timeout 900 $X map . > $OUT/$n.map.json 2> $OUT/$n.map.err < /dev/null; echo "== $n map $?"
 setsid node_modules/.bin/next dev -p $P -H localhost > $OUT/$n.dev 2>&1 < /dev/null & V=$!; for i in $(seq 120); do curl -s -m 90 -o /dev/null http://localhost:$P/ && break; sleep 1; done
 HOME=$H setsid $X serve "$(ls -d $H/.dui/projects/*/runs/* | tail -1)" --port $((P+1)) --server http://localhost:$P > $OUT/$n.dui 2>&1 < /dev/null & S=$!; for i in $(seq 100); do curl -s -o /dev/null http://127.0.0.1:$((P+1))/ && break; sleep .3; done
 timeout 1500 python3 $W/count.py $((P+1)) $n $OUT/$n.cards.json $shown 1300; kill -TERM -- -$S; kill -TERM -- -$V; sleep 2; }
app store store route:/users
app next next route:/unauthorized
echo "END bad=$bad"; exit $bad
