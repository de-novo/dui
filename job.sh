# Pictures of six pages of a public app before and after a change of the layout reads, and of a browser. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0; D=$PWD; mkdir -p $OUT/bin $OUT/pic $OUT/models; BASE=270278cbf60d5d8859800d58ea8e80aa0271ca4e
unset CARGO_PROFILE_DEV_DEBUG; export CARGO_PROFILE_RELEASE_DEBUG=0; set +e; W=$HOME/work; mkdir -p $W/web; echo x > $W/web/index.html; echo x > $W/web/x.wasm; export DUI_GPUI_WEB_DIR=$W/web NEXT_TELEMETRY_DISABLED=1 BROWSER=none
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libvulkan1 fonts-noto-core fonts-noto-color-emoji > $OUT/apt.log 2>&1
cargo build --release --locked -q -p dui && cp target/release/dui $W/dui-new && cargo build --release --locked -q --manifest-path apps/desktop/Cargo.toml --target-dir target && cp target/release/dui-desktop $W/ || { echo "BUILD FAILED"; exit 1; }
git fetch -q --depth 1 origin $BASE 2>/dev/null; git checkout -q $BASE && cargo build --release --locked -q -p dui && cp target/release/dui $W/dui-main || { echo "BASE FAILED"; exit 1; }
npm install --prefix $W/pnpm pnpm@11 > $OUT/pnpm.log 2>&1; export PATH=$W/pnpm/node_modules/.bin:$PATH
mkdir -p $W/store; cd $W/store; git init -q; git fetch -q --depth 1 https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc && git checkout -q FETCH_HEAD; if [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci --no-audit --no-fund; fi > $OUT/store.install 2>&1; echo "install $?"
node_modules/.bin/next build > $OUT/next.build 2>&1; echo "next build $?"
cat > $W/take.py <<'P'
import json,sys,time,urllib.error,urllib.parse,urllib.request
port,kind,out=sys.argv[1:4]; B=f'http://127.0.0.1:{port}'; get=lambda p:urllib.request.urlopen(B+p,timeout=120).read()
key=json.loads(get('/archive/runs.json'))[0]['key']
for r in sys.argv[4:]:
    for w,h in((1440,920),(390,844)):
        n=kind+r.replace('/','_')+f'.{w}'; t=since=time.time(); last=None; model=None; p={}
        while time.time()-t<240:
            a=json.loads(get('/api/live?'+f'run={key}&width={w}&height={h}&screen='+urllib.parse.quote('route:'+r,safe='')))
            s=next((x for x in a['screens'] if x['screen']=='route:'+r),None); p=(s or {}).get('picture') or {}; now=(s['condition'],p.get('number')) if s else None
            if now!=last:
                last,since=now,time.time()
                if p.get('number') is not None:
                    try: model=get(f"/api/live/model?number={p['number']}")
                    except urllib.error.HTTPError: last=None
            if now and now[0]=='current' and model and time.time()-since>10: break
            time.sleep(.5)
        ti=p.get('times') or {}
        print(n,last,'settled',bool(now and now[0]=='current'),'agrees',ti.get('layoutAgrees'),'partial',ti.get('partial'),'reads',(model or b'').count(b'data-dui-layout-read'),(s or {}).get('reason'),flush=True)
        if model:
            m=f'{out}/models/{n}.json'; open(m,'wb').write(model); open(f'{out}/{kind}.list','a').write(f'{m}\t{out}/pic/{n}.png\t{w}\t{h}\n')
P
P=4900; R="/ /analytics /tasks /users /calendar /settings/profile"
for k in new main; do P=$((P+2)); cd $W/store; H=$W/home-$k; mkdir -p $H; X=$W/dui-$k; HOME=$H timeout 900 $X map . > $OUT/$k.map.json 2> $OUT/$k.map.err < /dev/null; echo "== $k map $?"
 setsid node_modules/.bin/next start -p $P -H localhost > $OUT/$k.app 2>&1 < /dev/null & V=$!; for i in $(seq 120); do curl -s -m 90 -o /dev/null http://localhost:$P/ && break; sleep 1; done
 run=$(ls -d $H/.dui/projects/*/runs/* | tail -1); HOME=$H setsid $X serve $run --port $((P+1)) --server http://localhost:$P > $OUT/$k.dui 2>&1 < /dev/null & S=$!; for i in $(seq 100); do curl -s -o /dev/null http://127.0.0.1:$((P+1))/ && break; sleep .3; done
 python3 $W/take.py $((P+1)) $k $OUT $R; kill -TERM -- -$S; $W/dui-desktop --draw-cards $OUT/$k.list > $OUT/$k.draw 2>&1; echo "draw $?"
 [ $k = main ] && for s in "1440 920" "390 844"; do w=${s% *} h=${s#* }; for r in $R; do timeout 90 google-chrome --headless=new --no-sandbox --hide-scrollbars --force-device-scale-factor=2 --window-size=$w,$h --virtual-time-budget=15000 --screenshot=$OUT/pic/chrome$(echo $r | tr / _).$w.png http://localhost:$P$r > $OUT/chrome.log 2>&1; echo "chrome $r $w $?"; done; done; kill -TERM -- -$V; sleep 2; done
ls $OUT/pic | wc -l; echo END
