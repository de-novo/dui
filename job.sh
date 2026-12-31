# Which observed parts of a page get no answer, before and after, beside Chrome, and whether the pages of two other apps stay the same.
R=$PWD; W=$HOME/w; mkdir -p $W $OUT/chrome $OUT/pic; export npm_config_fund=false npm_config_audit=false ASTRO_TELEMETRY_DISABLED=1; set +e
OLD=7668e110be9e2b41b6cd218e95277d45dbff5abe; NEW=$(git rev-parse HEAD)
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libegl1 libgl1-mesa-dri fonts-liberation fonts-dejavu-core fonts-noto-color-emoji pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 > $OUT/apt.log 2>&1
for v in new old; do [ $v = old ] && git fetch -q --depth=1 origin $OLD && git checkout -q -f $OLD; cargo build --release --locked -p dui --bin dui > $OUT/build-$v.log 2>&1; echo "RESULT build $v $? $(git rev-parse HEAD)"; cp target/release/dui $W/dui-$v; done; git checkout -q -f $NEW
cargo build --release --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target --bin draw-models > $OUT/build-draw.log 2>&1; echo "RESULT build draw $?"; D=$R/adapters/render-gpui/target/release/draw-models
get(){ mkdir -p $W/$1; cd $W/$1; git init -q; git fetch -q --depth=1 $2 $3; git checkout -q -f FETCH_HEAD; }
( set -e; get astrowind https://github.com/onwidget/astrowind.git 14e1a691f80548dcc36370847b1a02c0d0b12821; npm ci --ignore-scripts; npx astro build ) > $OUT/app-astrowind.log 2>&1; echo "RESULT astrowind $?"
( set -e; get astro-paper https://github.com/satnaing/astro-paper.git 217c4e3362aa481951a6e1cc8ebde4a468f1074c; npx -y pnpm@11.28.11 install --frozen-lockfile --ignore-scripts; npx astro build ) > $OUT/app-astro-paper.log 2>&1; echo "RESULT astro-paper $?"
# A small page of the shapes that the change is about.
mkdir -p $W/shapes; cat > $W/shapes/index.html <<'H'
<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Shapes</title><style>body{margin:0;font:16px/1.5 Arial,sans-serif}main>div{margin:0 0 7px}.p{padding:12px}.f{display:flex}.n{margin:-16px}.b{height:20px;background:#9cf}.g{display:grid}</style></head><body><main>
<div class="p"><x-a><div class="f n"><i class="b">a</i></div></x-a></div><div id="r1" class="b"></div>
<div><x-a><div class="f n"><i class="b">a</i></div></x-a></div><div id="r2" class="b"></div>
<div class="p"><div class="b"></div><x-a><div class="f n"><i class="b">a</i></div></x-a><div class="b"></div></div><div id="r3" class="b"></div>
<div style="font-size:40px"><x-a style="font-size:60px;line-height:3"><div class="g"><i class="b">a</i></div></x-a></div><div id="r4" class="b"></div>
<div><x-a><div style="margin:12px 0 9px" class="b"></div></x-a></div><div id="r5" class="b"></div>
<div class="p"><x-a><div class="b"></div><div class="f" style="margin-top:14px"><i class="b">a</i></div></x-a></div><div id="r6" class="b"></div>
</main><script>new IntersectionObserver((all)=>{for(const e of all)e.target.dataset.seen=[e.boundingClientRect.x,e.boundingClientRect.y,e.boundingClientRect.width,e.boundingClientRect.height].join()}).observe(document.querySelector('#r1'));for(const id of ['r2','r3','r4','r5','r6'])new IntersectionObserver(([e])=>{const r=e.boundingClientRect;e.target.dataset.seen=[r.x,r.y,r.width,r.height].join()}).observe(document.getElementById(id))</script></body></html>
H
cat > $W/chrome.mjs <<'J'
// node chrome.mjs OUT BASE NAME: the page in Chrome at both sizes before any scrolling, and what its observers did
import { spawn } from "node:child_process"; import fs from "node:fs"; import os from "node:os";
const [out, base, label] = process.argv.slice(2); const dir = fs.mkdtempSync(os.tmpdir() + "/chrome-");
const b = spawn("google-chrome", ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${dir}`, "--no-sandbox", "--hide-scrollbars", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const ws = await new Promise((ok) => { let t = ""; b.stderr.on("data", (d) => { t += d; const m = t.match(/ws:\S+/); if (m) ok(m[0]); }); });
const sock = new WebSocket(ws); await new Promise((r) => (sock.onopen = r)); let id = 0; const wait = new Map();
sock.onmessage = (e) => { const m = JSON.parse(e.data); if (m.id) { wait.get(m.id)?.(m); wait.delete(m.id); } };
const call = (method, params = {}, sessionId) => new Promise((ok, no) => { wait.set(++id, (m) => (m.error ? no(new Error(method + m.error.message)) : ok(m.result))); sock.send(JSON.stringify({ id, method, params, sessionId })); });
const facts = `(()=>{const path=(e)=>{const p=[];for(;e&&e.nodeType===1;e=e.parentNode){let n=1;for(let s=e.previousElementSibling;s;s=s.previousElementSibling)if(s.localName===e.localName)n++;p.unshift(e.localName+'['+n+']')}return '/'+p.join('/')};
return JSON.stringify(Object.fromEntries([...document.querySelectorAll('body *')].map(e=>{const r=e.getBoundingClientRect();return[path(e),{seen:e.dataset.seen,cls:(e.getAttribute('class')||'').slice(0,90),opacity:getComputedStyle(e).opacity,box:[r.x,r.y,r.width,r.height]}]})))})()`;
for (const [width, height] of [[1440, 920], [390, 844]]) {
  const { targetId } = await call("Target.createTarget", { url: "about:blank" }); const s = (await call("Target.attachToTarget", { targetId, flatten: true })).sessionId;
  await call("Page.enable", {}, s); await call("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, s);
  await call("Page.navigate", { url: base }, s); await new Promise((r) => setTimeout(r, 7000));
  fs.writeFileSync(`${out}/${label}-${width}.json`, (await call("Runtime.evaluate", { expression: facts }, s)).result.value);
  fs.writeFileSync(`${out}/${label}-${width}.png`, Buffer.from((await call("Page.captureScreenshot", { format: "png" }, s)).data, "base64"));
  await call("Target.closeTarget", { targetId });
}
b.kill(); await new Promise((r) => b.on("exit", r)); fs.rmSync(dir, { recursive: true, force: true }); process.exit(0);
J
cat > $W/sum.py <<'J'
import collections,json,sys
rep,model,chrome,name=sys.argv[1:]; r=json.load(open(rep)); c=json.load(open(chrome)); d=json.load(open(model)); d=d.get('model',d)
x=r['measurementReads']['intersections']; print(name,'targets',x['targets'],'checks',x['checks'],'without an answer',x['unknownChecks'],'targets without an answer',x['unknownTargets'],'delivered',x['deliveredEntries'])
print('  note:',[n['message'] for n in d.get('diagnostics',[]) if n['code']=='unproven-size'])
L=r['layoutBridge']['rounds'][-1]['unresolvedMeasurementEvidence'] if 'layoutBridge' in r else []
print('  unproven boxes:',collections.Counter(e['reasons'][0][:130] for e in L).most_common(8))
O=[]
def w(o):
    if isinstance(o,dict):
        if 'tag' in o:
            p=o.get('props',{}); g=lambda k:(p.get(k) or {}).get('value')
            if 'IntersectionObserver' in (g('data-dui-measurement-reads') or ''): O.append((g('data-dui-execution-xpath'),g('data-dui-measurement'),[s['value'] for s in o.get('style',[]) if s['property']=='opacity']))
            s=g('data-seen'); q=g('data-dui-execution-xpath')
            if q in c and c[q].get('seen'): print('  ',q.split('/')[-1],'dui',s,'chrome',c[q]['seen'],'SAME' if s==c[q]['seen'] else 'OTHER')
        for v in o.values(): w(v)
    elif isinstance(o,list):
        for v in o: w(v)
w(d['components']); inside=[o for o in O if o[0] in c and c[o[0]]['box'][1]<(920 if '1440' in name else 844) and c[o[0]]['box'][1]+c[o[0]]['box'][3]>0]
print('  elements marked without an answer:',len(O),'of them in the window in Chrome:',len(inside)); [print('    ',o[0],json.dumps(o[2])[:200],'chrome opacity',c[o[0]]['opacity']) for o in inside[:12]]
J
expand(){ # app component root
 cd $W/$1; [ -s $W/$1.map ] || { if [ $1 = shapes ]; then $W/dui-new map --html-dir . ; else $W/dui-new map .; fi > $W/$1.map 2> $OUT/map-$1.err; }; M=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $W/$1.map); }
serve(){ (cd $2 && exec python3 -I -m http.server $1 --bind 127.0.0.1 > /dev/null 2>&1) & sleep 2; }
serve 7001 $W/astrowind/dist; serve 7002 $W/shapes
node $W/chrome.mjs $OUT/chrome http://127.0.0.1:7001/ astrowind; node $W/chrome.mjs $OUT/chrome http://127.0.0.1:7002/ shapes
for a in "shapes index.html#document ." "astrowind astro:/ dist"; do set -- $a; app=$1 id=$2 root=$3; expand $app
 for s in "1440 920" "390 844"; do set -- $s; for v in old new; do timeout 300 $W/dui-$v expand $M/source-model.json --component "$id" --width $1 --height $2 --out $W/$v.json --execute --execute-root $root --execution-report $W/$v-rep.json > $W/$v.txt 2>&1 < /dev/null; echo "expand $app $1 $v $?"
  python3 -I $W/sum.py $W/$v-rep.json $W/$v.json $OUT/chrome/$app-$1.json "$app-$1-$v"; gzip -c $W/$v-rep.json > $OUT/$app-$1-$v-rep.json.gz
  python3 -I -c 'import json,sys;json.dump(json.load(open(sys.argv[1])),open(sys.argv[2],"w"))' $W/$v.json $W/m-$app-$1-$v.json; printf "$W/m-$app-$1-$v.json\t$OUT/pic/$app-$1-$v.png\t$1\t$2\n" >> $W/draw.txt; done; done; done
$D $W/draw.txt > $OUT/draw.log 2>&1; echo "RESULT draw $?"; tail -n 3 $OUT/draw.log
# Two apps: every page, both sizes.
cd $W/astro-paper; expand astro-paper; same=0; for id in $(python3 -I -c 'import json,sys;m=json.load(open(sys.argv[1]));m=m.get("model",m);print("\n".join(c["id"] for c in m["components"]))' $M/source-model.json); do for s in "1440 920" "390 844"; do set -- $s; for v in old new; do timeout 200 $W/dui-$v expand $M/source-model.json --component "$id" --width $1 --height $2 --out $W/$v.json --execute --execute-root dist > /dev/null 2>&1 < /dev/null || echo "not expanded $v $id $1"; done; if cmp -s $W/old.json $W/new.json; then same=$((same+1)); else echo "DIFFERENT astro-paper $id $1"; fi; done; done; echo "RESULT astro-paper same $same"
cd $W/astrowind; expand astrowind; same=0; for id in $(python3 -I -c 'import json,sys;m=json.load(open(sys.argv[1]));m=m.get("model",m);print("\n".join(c["id"] for c in m["components"] if c["id"]!="astro:/"))' $M/source-model.json); do for v in old new; do timeout 200 $W/dui-$v expand $M/source-model.json --component "$id" --width 1440 --height 920 --out $W/$v.json --execute --execute-root dist > /dev/null 2>&1 < /dev/null || echo "not expanded $v $id"; done; if cmp -s $W/old.json $W/new.json; then same=$((same+1)); else echo "DIFFERENT astrowind $id: notes $(grep -c unproven-size $W/old.json) -> $(grep -c unproven-size $W/new.json)"; fi; done; echo "RESULT astrowind other pages same $same"
cd $R; cargo test --locked -p dui-layout-reads > $OUT/tests.log 2>&1; echo "RESULT tests $?"; grep -E "^test result|FAILED" $OUT/tests.log | head; cargo clippy --locked -p dui-layout-reads --all-targets -- -D warnings -D clippy::unwrap_used > $OUT/clippy.log 2>&1; echo "RESULT clippy $?"
cargo test --locked -p dui --test browserless_expand_cli > $OUT/cli.log 2>&1; echo "RESULT cli tests $?"; grep -E "^test result|FAILED" $OUT/cli.log | head -n 30
