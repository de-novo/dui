# Formula pages with the program before and after.
R=$PWD; W=$HOME/w; mkdir -p $W $OUT/logs; export npm_config_fund=false npm_config_audit=false NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false BROWSER=none HUSKY=0
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libegl1 libgl1-mesa-dri fonts-liberation psmisc > $OUT/logs/apt.log 2>&1
b(){ cargo build --release --locked -p dui --bin dui && cargo build --release --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target --bin draw-models && cp target/release/dui $W/dui-$1 && cp adapters/render-gpui/target/release/draw-models $W/draw-$1; }
git rev-parse HEAD; b new > $OUT/logs/build-new.log 2>&1 || { tail -n 30 $OUT/logs/build-new.log; exit 1; }
git checkout -q -f 1bf31d25bfa50f03fe9a9dd315d45059f697858a; git rev-parse HEAD; b old > $OUT/logs/build-old.log 2>&1 || { tail -n 30 $OUT/logs/build-old.log; exit 1; }
# angular-realworld: #2980 twice, and #3114 with #3209 on top of it.
set +e; F=$W; W=$HOME/a; mkdir -p $W; for x in dui draw; do cp $F/$x-old $W/$x-old; cp $F/$x-old $W/$x-old2; cp $F/$x-new $W/$x-new; done
APPS=angular-realworld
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
lane & lane & wait; df -h / | tail -n 1
W=$F; cd $R
# Formulas with KaTeX, MathJax and plain MathML with both programs, and a map saved by the program before.
set +e; export W K MJ; cd $HOME
(set -e; mkdir -p $W/k; cd $W/k; echo '{"private":true}' > package.json; npm install --ignore-scripts --no-audit --no-fund katex@0.19.1 mathjax-full@3.2.2) > $OUT/logs/katex.log 2>&1; K=$W/k/node_modules/katex; MJ=$W/k/node_modules
cat > $W/gen.cjs <<'GEN_END'
const k=require(process.argv[2]);const fs=require('fs');
const f=['x=\\frac{-b\\pm\\sqrt{b^2-4ac}}{2a}','\\sum_{i=0}^{n} i^2=\\int_0^1 f(x)\\,dx'];
const head=t=>`<!doctype html>\n<html lang="en"><head><meta charset="utf-8"><title>${t}</title><link rel="stylesheet" href="katex.min.css"></head><body style="margin:24px;font-family:sans-serif">\n<h1>${t}</h1>\n`;
const d=process.argv[3];
fs.writeFileSync(d+'/index.html',head('KaTeX')+'<p><a href="mathml.html">MathML</a> <a href="mathjax.html">MathJax</a></p>\n'+f.map(x=>`<p>Text ${k.renderToString(x)} text</p>\n${k.renderToString(x,{displayMode:true})}\n`).join('')+'</body></html>\n');
fs.writeFileSync(d+'/mathml.html',head('MathML')+f.map(x=>`<p>Text ${k.renderToString(x,{output:'mathml'})} text</p>\n`).join('')+'<p style="display:math;font-size:math;text-transform:math-auto;math-style:compact">Words</p></body></html>\n');
GEN_END
cat > $W/genmj.cjs <<'GEN_END'
// genmj.cjs NODE_MODULES OUT : a page as MathJax 3 leaves it, pictures of the formulas and a hidden MathML copy
const m=process.argv[2]+'/mathjax-full/js/',fs=require('fs');
const {mathjax}=require(m+'mathjax.js'),{TeX}=require(m+'input/tex.js'),{SVG}=require(m+'output/svg.js'),{liteAdaptor}=require(m+'adaptors/liteAdaptor.js'),{RegisterHTMLHandler}=require(m+'handlers/html.js'),{AssistiveMmlHandler}=require(m+'a11y/assistive-mml.js'),{AllPackages}=require(m+'input/tex/AllPackages.js');
const a=liteAdaptor();AssistiveMmlHandler(RegisterHTMLHandler(a));
const svg=new SVG({fontCache:'none'}),d=mathjax.document('',{InputJax:new TeX({packages:AllPackages}),OutputJax:svg});
const f=['x=\\frac{-b\\pm\\sqrt{b^2-4ac}}{2a}','\\sum_{i=0}^{n} i^2=\\int_0^1 f(x)\\,dx'];
const body=f.map(x=>'<p>Text '+a.outerHTML(d.convert(x,{display:false}))+' text</p>\n'+a.outerHTML(d.convert(x,{display:true}))+'\n').join('');
fs.writeFileSync(process.argv[3]+'/mathjax.html','<!doctype html>\n<html lang="en"><head><meta charset="utf-8"><title>MathJax</title><style>'+a.textContent(svg.styleSheet(d))+'</style></head><body style="margin:24px;font-family:sans-serif">\n<h1>MathJax</h1>\n'+body+'</body></html>\n');
GEN_END
cat > $W/run.sh <<'RUN_END'
# W: folder with dui-old dui-new draw-old draw-new gen.cjs, K: katex package. Maps a page with KaTeX and one with
# plain MathML with both programs, draws each, and draws the map of the old program with the new one.
set +e; mkdir -p $W/f; cd $W/f; cp $W/gen.cjs $W/genmj.cjs .; for v in old new; do ln -sf $W/dui-$v $W/draw-$v .; done; W=$W/f; mkdir -p page res; cp -R $K/dist/katex.min.css $K/dist/fonts page/; node gen.cjs $K page; node genmj.cjs $MJ page
echo '{"name":"formula-page","version":"1.0.0","private":true}' > page/package.json
for v in old new; do mkdir -p home-$v; (cd page; HOME=$W/home-$v $W/dui-$v map . > $W/res/map-$v.json 2> $W/res/map-$v.err); echo "$v map $?"
 r=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' res/map-$v.json); echo $r > run-$v; ls $r | grep -v '^asset-' ; done
split(){ python3 -I - "$1" "$2" <<'P'
import json,sys
d=json.load(open(sys.argv[1])); s=d.get('screens') or d
print(sys.argv[2], [ (x.get('id') or x.get('route') or x.get('screen')) for x in s] if isinstance(s,list) else list(d)[:20])
P
}
split $(cat run-old)/expanded-model.json old; split $(cat run-new)/expanded-model.json new
one(){ # NAME DUI MODEL COMPONENT WIDTH HEIGHT
 HOME=$W/home-new $W/$2 expand $3 --component $4 --width $5 --height $6 --out $W/res/$1.model.json > $W/res/$1.log 2>&1; echo "$1 expand $?"; }
S='1440 920
390 844'
for p in index:katex mathml:mathml mathjax:mathjax; do while read x y; do c="${p%:*}.html#document" n=${p#*:}-$x
 one $n-old dui-old $(cat run-old)/source-model.json $c $x $y; one $n-new dui-new $(cat run-new)/source-model.json $c $x $y
 one $n-saved dui-new $(cat run-old)/source-model.json $c $x $y
 for v in old new saved; do d=draw-new; [ $v = old ] && d=draw-old; printf "$W/res/$n-$v.model.json\t$W/res/$n-$v.png\t$x\t$y\n" >> $d.txt; done
 printf "$W/res/$n-old.model.json\t$W/res/$n-oldmodel.png\t$x\t$y\n" >> draw-new.txt
done <<< "$S"; done
for v in old new; do (cd $W; ./draw-$v draw-$v.txt > res/draw-$v.log 2>&1); echo "draw $v $?"; done
for n in katex-1440 katex-390 mathml-1440 mathml-390 mathjax-1440 mathjax-390; do for v in new saved oldmodel; do cmp -s res/$n-old.png res/$n-$v.png && echo "RESULT $n old = $v" || echo "RESULT $n old differs from $v"; done
 cmp -s res/$n-new.png res/$n-saved.png && echo "RESULT $n new = saved" || echo "RESULT $n new differs from saved"; done
for n in katex mathml mathjax; do for v in old new saved oldmodel; do echo "RESULT reports $n $v"; python3 -I - res/$n-1440-$v.png.json <<'P'
import json,sys
d=json.load(open(sys.argv[1])); out=[]
def w(x):
    if isinstance(x,dict):
        if 'reason' in x: out.append(f"{x.get('property')}={x.get('text')}: {x['reason']}")
        for v in x.values(): w(v)
    elif isinstance(x,list):
        for v in x: w(v)
w(d)
for l in sorted(set(out)): print('  ',l[:200],'x',out.count(l))
t=json.dumps(d.get('texts',[]),ensure_ascii=False)
print('   words painted:',len(d.get('texts',[])),'; the source of the formula (annotation) painted:', 'frac{' in t or 'sum_' in t)
P
done; done
# The saved map in the viewer of the new program.
mkdir -p web; echo v > web/index.html; : > web/v.wasm
HOME=$W/home-new DUI_GPUI_WEB_DIR=$W/web setsid $W/dui-new serve "$(cat run-old)" --port 5987 > res/serve.log 2>&1 < /dev/null & S1=$!
curl -s -o /dev/null --retry 30 --retry-connrefused --retry-delay 1 http://127.0.0.1:5987/; echo "saved map served: $(curl -s http://127.0.0.1:5987/archive/runs.json | head -c 400)"; kill -- -$S1; true
RUN_END
bash $W/run.sh; W=$W/f; cd $W
for p in index:katex mathml:mathml mathjax:mathjax; do for s in 1440,920 390,844; do google-chrome --headless=new --no-sandbox --hide-scrollbars --allow-file-access-from-files --window-size=$s --screenshot=$W/res/${p#*:}-${s%,*}-chrome.png file://$W/page/${p%:*}.html > /dev/null 2>&1; done; done
cp -R res $OUT/res; cp -R page $OUT/page; true
set +e
# The checks that cannot start on the PR while it conflicts with main.
cd $R; git checkout -q -f 97ac53a8704a6f705802e8c6db9e6562f3ba134b; git rev-parse HEAD; sudo apt-get install -y -q --no-install-recommends              build-essential             fonts-dejavu-core             pkg-config             libfontconfig-dev             libwayland-dev             libxkbcommon-dev             libxcb1-dev  > $OUT/logs/apt2.log 2>&1
unset NEXT_TELEMETRY_DISABLED ASTRO_TELEMETRY_DISABLED NG_CLI_ANALYTICS BROWSER HUSKY; export CARGO_TERM_COLOR=never
t(){ n=$1; shift; "$@" > $OUT/logs/$n.log 2>&1; echo "RESULT $n exit $?: $(grep -E '^test result' $OUT/logs/$n.log | awk '{p+=$4;f+=$6}END{print p+0" passed, "f+0" failed"}')"; grep -E '^(error|warning: unused)|FAILED|panicked' $OUT/logs/$n.log | head -20; true; }
#done t clippy cargo clippy --locked -p dui-core -p dui-css -p dui-layout-reads -p dui-layout -p dui-expand -p dui-lang-typescript --all-targets -- -D warnings
t gpui-clippy cargo clippy --locked --manifest-path adapters/render-gpui/Cargo.toml --all-targets -- -D warnings
t gpui-tests cargo test --locked --no-fail-fast --manifest-path adapters/render-gpui/Cargo.toml
t tests cargo test --locked --no-fail-fast -p dui-core -p dui-css -p dui-layout-reads -p dui-layout -p dui-expand -p dui-lang-typescript
bad=0; [ ! -e $HOME/a/bad ] || { echo "an app was not compared"; bad=1; }
grep -hE "^test .*FAILED|^error" $OUT/logs/gpui-clippy.log $OUT/logs/gpui-tests.log $OUT/logs/tests.log && bad=1
exit $bad
