# Tests of one change to the layout reads, then pictures of a public app before and after it. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0; mkdir -p $OUT/bin $OUT/pic
t() { n=$1; shift; "$@" > $OUT/$n.log 2>&1 || bad=1; grep "test result\|--- FAILED\|panicked at\|^error\|left:\|right:" $OUT/$n.log | tail -25 || true; echo "END $n bad=$bad"; }
t reads cargo test --locked -q -p dui-layout-reads
t layout cargo test --locked -q -p dui-layout
t panel cargo test --locked -q -p dui --test browserless_expand_cli panel
t expand cargo test --locked -q -p dui-expand
t html cargo test --locked -q -p dui-render-browserless
t clippy cargo clippy --locked -q -p dui-layout -p dui-layout-reads -p dui --all-targets -- -D warnings
D=$PWD; BASE=1f720600f67cbaa96714b9e7912264d43302d154
cargo test --locked -q -p dui --test browserless_expand_cli > $OUT/tests.log 2>&1 || bad=1; grep "test result\|--- FAILED\|panicked at\|^error" $OUT/tests.log | tail -20 || true; echo "END tests bad=$bad"
unset CARGO_PROFILE_DEV_DEBUG; export CARGO_PROFILE_RELEASE_DEBUG=0; set +e; W=$HOME/work; mkdir -p $W/web; echo x > $W/web/index.html; echo x > $W/web/x.wasm; export DUI_GPUI_WEB_DIR=$W/web NEXT_TELEMETRY_DISABLED=1 BROWSER=none
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libvulkan1 fonts-noto-core fonts-noto-color-emoji > $OUT/apt.log 2>&1
cargo build --release --locked -q -p dui && cp target/release/dui $W/dui-new && cp target/release/dui $OUT/bin/ && cargo build --release --locked -q --manifest-path apps/desktop/Cargo.toml --target-dir target && cp target/release/dui-desktop $W/ || { echo "BUILD FAILED"; exit 1; }
git fetch -q --depth 1 origin $BASE 2>/dev/null; git checkout -q $BASE && cargo build --release --locked -q -p dui && cp target/release/dui $W/dui-main || { echo "BASE FAILED"; exit 1; }
npm install --prefix $W/pnpm pnpm@11 > $OUT/pnpm.log 2>&1; export PATH=$W/pnpm/node_modules/.bin:$PATH
mkdir -p $W/store; cd $W/store; git init -q; git fetch -q --depth 1 https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc && git checkout -q FETCH_HEAD; if [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci --no-audit --no-fund; fi > $OUT/store.install 2>&1; echo "install $?"
cat > $W/take.py <<'P'
import json,os,sys,time,urllib.request,urllib.parse
port,kind,run_dir,out=sys.argv[1:5]; B=f'http://127.0.0.1:{port}'; get=lambda p:urllib.request.urlopen(B+p,timeout=120).read()
key=json.loads(get('/archive/runs.json'))[0]['key']; todo=[]
for r in sys.argv[5:]:
    for w,h in((1440,920),(390,844)):
        t=time.time(); last=None; since=t; s=None
        while time.time()-t<120:
            a=json.loads(get('/api/live?'+f'run={key}&width={w}&height={h}&screen='+urllib.parse.quote('route:'+r,safe='')))
            s=next((x for x in a['screens'] if x['screen']=='route:'+r),None); now=(s['condition'],(s.get('picture') or {}).get('number')) if s else None
            if now!=last: last,since=now,time.time()
            if s and s['condition']=='current' and s.get('picture') and time.time()-since>12: break
            time.sleep(.5)
        n=kind+r.replace('/','_')+f'.{w}'; p=(s or {}).get('picture') or {}; print(n,last,'agrees',(p.get('times') or {}).get('layoutAgrees'),flush=True)
        if p.get('number') is None: continue
        m=f'{run_dir}/{n}.json'; open(m,'wb').write(get(f"/api/live/model?number={p['number']}")); todo.append(f'{m}\t{out}/{n}.png\t{w}\t{h}')
open(f'{out}/{kind}.list','w').write('\n'.join(todo)+'\n')
P
P=4900; R="/chat / /analytics /mail /tasks /users /calendar /settings/profile"
for k in new main; do P=$((P+2)); cd $W/store; H=$W/home-$k; mkdir -p $H; X=$W/dui-$k; HOME=$H timeout 900 $X map . > $OUT/$k.map.json 2> $OUT/$k.map.err < /dev/null; echo "== $k map $?"
 setsid node_modules/.bin/next dev -p $P -H localhost > $OUT/$k.dev 2>&1 < /dev/null & V=$!; for i in $(seq 120); do curl -s -m 90 -o /dev/null http://localhost:$P/ && break; sleep 1; done; for r in $R; do curl -s -m 120 -o /dev/null http://localhost:$P$r; done
 run=$(ls -d $H/.dui/projects/*/runs/* | tail -1); HOME=$H setsid $X serve $run --port $((P+1)) --server http://localhost:$P > $OUT/$k.dui 2>&1 < /dev/null & S=$!; for i in $(seq 100); do curl -s -o /dev/null http://127.0.0.1:$((P+1))/ && break; sleep .3; done
 python3 $W/take.py $((P+1)) $k $run $OUT/pic $R; kill -TERM -- -$S; $W/dui-desktop --draw-cards $OUT/pic/$k.list > $OUT/$k.draw 2>&1; echo "draw $?"; tail -2 $OUT/$k.draw | cut -c1-300; mkdir -p $OUT/models; cp $run/$k*.json $OUT/models/
 [ $k = main ] && for s in "1440 920" "390 844"; do w=${s% *} h=${s#* }; for r in $R; do timeout 90 google-chrome --headless=new --no-sandbox --hide-scrollbars --force-device-scale-factor=2 --window-size=$w,$h --virtual-time-budget=15000 --screenshot=$OUT/pic/chrome$(echo $r | tr / _).$w.png http://localhost:$P$r > $OUT/chrome.log 2>&1; echo "chrome $r $w $?"; done; done; kill -TERM -- -$V; sleep 2; done
ls $OUT/pic | wc -l; echo "END bad=$bad"; exit $bad
