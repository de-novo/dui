# One app of the ten-app comparison, for a removal: every screen live with the program before and after, its model and its pictures
# at 1440x920 and 390x844. The program before runs twice, to see what differs between two equal runs.
R=$PWD; W=$HOME/w; mkdir -p $W $OUT/logs; export npm_config_fund=false npm_config_audit=false NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false BROWSER=none HUSKY=0
APPS=angular-realworld
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libegl1 libgl1-mesa-dri fonts-liberation psmisc > $OUT/logs/apt.log 2>&1
b(){ cargo build --release --locked -p dui --bin dui && cargo build --release --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target --bin draw-models && cp target/release/dui $W/dui-$1 && cp adapters/render-gpui/target/release/draw-models $W/draw-$1; }
cp -R fixtures/large-router $W/large-router-src
# First: is everything here? The commits, the app and its server.
git cat-file -e 3066f314d7fc51219a93bc6bdad08fc31d358a72^{commit} && git cat-file -e 1bf31d25bfa50f03fe9a9dd315d45059f697858a^{commit} || { echo "a commit is missing"; exit 1; }
(set -e; git init -q $W/first; cd $W/first; git fetch -q --depth=1 https://github.com/realworld-apps/angular-realworld-example-app.git a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c; git checkout -q -f FETCH_HEAD; git submodule update -q --init --depth 1 realworld; npx -y bun@1.3 install --frozen-lockfile --ignore-scripts) > $OUT/logs/first.log 2>&1 || { tail -n 20 $OUT/logs/first.log; echo "the app does not install"; exit 1; }
(cd $W/first; env -u CI timeout 90 node_modules/.bin/ng serve --port 5999 --host localhost > $OUT/logs/first-dev.log 2>&1 < /dev/null) & 
curl -s -f -o /dev/null --retry 60 --retry-all-errors --retry-delay 1 -m 60 http://localhost:5999/ && ! grep -q ERROR $OUT/logs/first-dev.log || { tail -n 20 $OUT/logs/first-dev.log; echo "the app does not start"; exit 1; }
echo "commits, install and server are fine"; wait; rm -rf $W/first
git rev-parse HEAD; b new > $OUT/logs/build-new.log 2>&1 || { tail -n 30 $OUT/logs/build-new.log; exit 1; }
git checkout -q -f 3066f314d7fc51219a93bc6bdad08fc31d358a72; git rev-parse HEAD; b old > $OUT/logs/build-old.log 2>&1 || { tail -n 30 $OUT/logs/build-old.log; exit 1; }
cp $W/dui-old $W/dui-old2; cp $W/draw-old $W/draw-old2
VS="old new old2" MORE=
cat > $W/ask.cjs <<'J'
const [port,w,h,out,...only]=process.argv.slice(2),fs=require('fs');const b='http://127.0.0.1:'+port,t0=Date.now();
const js=async(u,ms=45000)=>(await fetch(u,{signal:AbortSignal.timeout(ms)})).json();
const url=(key,screen,since)=>{const u=new URL(b+'/api/live');for(const [k,v] of Object.entries({run:key,screen,width:w,height:h,viewer:'m',...(since!==undefined&&{since})}))u.searchParams.set(k,v);return u};
(async()=>{const key=(await js(b+'/archive/runs.json'))[0].key;let list=only;
if(!list.length){const d=await js(url(key,'route:/'));list=(d.screens||[]).map(s=>s.screen)}
console.log('screens',list.length);const done={};
for(const screen of list){let since,last,t=Date.now();while(Date.now()-t<(+process.env.EACH||60000)){let d;try{d=await js(url(key,screen,since))}catch(e){last={condition:'no answer '+e};continue}
 since=d.revision;last=(d.screens||[]).find(s=>s.screen===screen)||last;if(last&&['current','failed','unbuilt','silent'].includes(last.condition))break}
 const f=screen.replace(/[^\w-]+/g,'_');if(last?.picture)fs.writeFileSync(`${out}/${f}.model.json`,Buffer.from(await (await fetch(b+'/api/live/model?number='+last.picture.number)).arrayBuffer()));
 done[screen]={file:f,...last};console.log(((Date.now()-t0)/1000).toFixed(0),screen,last?.condition,(last?.reason||'').slice(0,160));fs.writeFileSync(out+'/screens.json',JSON.stringify(done,null,1))}
process.exit()})().catch(e=>{console.log(String(e));process.exit(1)});
J
cat > $W/cmp.py <<'J'
import glob,os,re,sys,hashlib,shutil
W,OUT=sys.argv[1:]
def norm(b):
    # Differ between two equal runs: run ids, the build, temporary folders, times of a download, and the hash of the page with these in it.
    for a,r in((rb'\b000\d{13}-[A-Za-z0-9_-]{6}',b'RUN'),(rb'0\.0\.1-dev\+[0-9a-f]+',b'BUILD'),(rb'/tmp/dui-\w{6}(/\.tmp\w{6})?',b'/tmp/T'),(rb'\?X-Amz-[^"]*',b''),(rb'\bfaq-[a-z0-9]{6}\b',b'faq-ID'),(rb'"fetchedAt":\s?"[^"]*"',b'"fetchedAt":""'),(rb'("path":\s?"browserless-dom\.json"[^{}]{0,80}"sha256":\s?")[0-9a-f]{64}',rb'\1')): b=re.sub(a,r,b)
    return b
def read(v,sub,end,f=lambda b:b): return {os.path.basename(p):hashlib.sha256(f(open(p,'rb').read())).hexdigest() for p in glob.glob(f'{W}/out-{v}/{sub}*{end}')}
for what,sub,end,f in(('models','','.model.json',norm),('pictures','pic/','.png',lambda b:b)):
    o,n,o2=(read(v,sub,end,f) for v in('old','new','old2'))
    d=lambda a,b:sorted(k for k in a.keys()|b.keys() if a.get(k)!=b.get(k))
    print(f'RESULT {what}: old {len(o)} new {len(n)} again {len(o2)}; old/new different {len(d(o,n))} {d(o,n)[:12]}; old/again different {len(d(o,o2))} {d(o,o2)[:12]}')
    for k in d(o,n)[:12]:
        for v in('old','new','old2'):
            p=f'{W}/out-{v}/{sub}{k}'
            if os.path.exists(p): os.makedirs(f'{OUT}/diff/{v}',exist_ok=True); shutil.copy(p,f'{OUT}/diff/{v}/{k}')
J
cat > $W/app.sh <<'APP_END'
# app.sh APP PORT: installs one app, runs each program of $VS live on it, draws what it shows, removes the app.
A=$1 P=$2 V=$((P+500)); T=$W/$A; O0=$OUT/logs/$A; mkdir -p $T/web $O0; sub=.; echo v > $T/web/index.html; : > $T/web/v.wasm; export EACH=90000
get(){ git init -q $T/app; cd $T/app; git fetch -q --depth=1 $1 $2; git checkout -q -f FETCH_HEAD; }
pn(){ npx -y pnpm@11.28.11 install --frozen-lockfile --ignore-scripts; }
prepare(){ set -e; case $A in
 next-shadcn-admin) get https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; npm ci --ignore-scripts; npm run build;;
 shadcn-store) get https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc; pn; npx next build;;
 shadcn-admin) get https://github.com/satnaing/shadcn-admin.git e16c87f213a5ba5e45964e9b67c792105ec74d26; pn;;
 shadcn-vue-admin) get https://github.com/Whbbit1999/shadcn-vue-admin.git 8979c8e0b454b72071dde2d5d304e917ac142234; pn;;
 angular-realworld) get https://github.com/realworld-apps/angular-realworld-example-app.git a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c; git -c submodule.fetchJobs=2 submodule update -q --init --depth 1 realworld; npx -y bun@1.3 install --frozen-lockfile --ignore-scripts;;
 astrowind) get https://github.com/onwidget/astrowind.git 14e1a691f80548dcc36370847b1a02c0d0b12821; npm ci --ignore-scripts; npx astro build;;
 astro-paper) get https://github.com/satnaing/astro-paper.git 217c4e3362aa481951a6e1cc8ebde4a468f1074c; pn; npx astro build;;
 memos) get https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61; cd web; pn;;
 frigate) get https://github.com/blakeblackshear/frigate.git 9e4d0a6ba192bceeb86e49c33c7bd16833b1eb0b; cd web; npm ci --ignore-scripts;;
 large-router) cp -R $W/large-router-src $T/app; cd $T/app; npm ci --ignore-scripts;;
esac; }
(prepare) > $O0/install.log 2>&1; [ $? = 0 ] || { echo "RESULT $A NOT COMPARED: not installed"; touch $W/bad; tail -n 20 $O0/install.log; exit 1; }
case $A in memos|frigate) sub=web;; esac; cd $T/app/$sub
case $A in
 next-shadcn-admin|shadcn-store) C="node_modules/.bin/next dev -p $P -H localhost";;
 angular-realworld) C="node_modules/.bin/ng serve --port $P --host localhost";;
 astrowind|astro-paper) C="node_modules/.bin/astro dev --port $P --host localhost";;
 frigate) C="npx -y -p node@24 -- node node_modules/.bin/vite --port $P --strictPort --host localhost";;
 *) C="node_modules/.bin/vite --port $P --strictPort --host localhost";;
esac
for v in $VS; do O=$T/out-$v; H=$T/home-$v; mkdir -p $O/pic $O/narrow $H; L=$O0/$v
 HOME=$H timeout 900 $W/dui-$v map . > $L-map.json 2> $L-map.err; echo "$A $v map $?"; run=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $L-map.json)
 HOME=$H setsid env -u CI $C > $L-dev.log 2>&1 < /dev/null & D=$!
 curl -s -o /dev/null --retry 120 --retry-connrefused --retry-delay 1 -m 180 http://localhost:$P/
 HOME=$H DUI_GPUI_WEB_DIR=$T/web setsid $W/dui-$v serve "$run" --port $V --server http://localhost:$P > $L-serve.log 2>&1 < /dev/null & S=$!
 curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://127.0.0.1:$V/
 node $W/ask.cjs $V 1440 920 $O > $L-ask.log 2>&1; tail -n 1 $L-ask.log; cp $O/screens.json $L-screens.json
 [ -n "$MORE" ] && . $W/more.sh
 kill -- -$S -$D 2>/dev/null; fuser -k $P/tcp $V/tcp 2>/dev/null; sleep 3
 # An app without one picture says nothing: the job must not read as "equal".
 ls $O/*.model.json > /dev/null 2>&1 || { echo "RESULT $A NOT COMPARED: $v drew no screen"; tail -n 20 $L-dev.log; touch $W/bad; rm -rf $T; exit 1; }
 for m in $O/*.model.json; do [ -f "$m" ] || continue; n=$(basename $m .model.json); printf "$m\t$O/pic/$n-1440.png\t1440\t920\n"; [ -z "$MORE" ] && printf "$m\t$O/pic/$n-390.png\t390\t844\n"; done > $O/draw.txt
 for m in $O/narrow/*.model.json; do [ -f "$m" ] && printf "$m\t$O/pic/$(basename $m .model.json)-390.png\t390\t844\n"; done >> $O/draw.txt
 [ -s $O/draw.txt ] && $W/draw-$v $O/draw.txt > $L-draw.log 2>&1; echo "$A $v draw $?"
done
python3 -I $W/cmp.py $T $OUT/$A | sed "s/^RESULT/RESULT $A/"
mkdir -p $OUT/some/$A; for p in $(ls $T/out-new/pic/*.png | head -4); do cp $p $OUT/some/$A/; done
rm -rf $T
APP_END
export W R OUT VS MORE
# Two apps beside each other: two of the heavy ones never wait for one lane.
set -- $APPS; i=0; : > $W/queue; for a in $APPS; do echo "$a $((5480+i))" >> $W/queue; i=$((i+1)); done
lane(){ while :; do l=$(flock $W/lock bash -c "head -n 1 $W/queue; sed -i 1d $W/queue"); [ -n "$l" ] || break; bash $W/app.sh $l 2>&1; done; }
lane & lane & wait; df -h / | tail -n 1; [ ! -e $W/bad ] || { echo "an app was not compared"; exit 1; }
