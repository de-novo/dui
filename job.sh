# How many screens of ten apps say that they may be incomplete, at both sizes, and some of these pages in Chrome.
R=$PWD; W=$HOME/w; mkdir -p $W $OUT/logs; export npm_config_fund=false npm_config_audit=false NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false BROWSER=none HUSKY=0
APPS="next-shadcn-admin shadcn-store shadcn-admin shadcn-vue-admin angular-realworld astrowind astro-paper memos frigate large-router"
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libegl1 libgl1-mesa-dri fonts-liberation fonts-dejavu-core fonts-noto-color-emoji psmisc ffmpeg pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 > $OUT/logs/apt.log 2>&1
b(){ cargo build --release --locked -p dui --bin dui && cargo build --release --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target --bin draw-models && cp target/release/dui $W/dui-$1 && cp adapters/render-gpui/target/release/draw-models $W/draw-$1; }
cp -R fixtures/large-router $W/large-router-src
git rev-parse HEAD; b new > $OUT/logs/build-new.log 2>&1 || { tail -n 30 $OUT/logs/build-new.log; exit 1; }
VS=new MORE=1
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
cat > $W/more.sh <<'MORE_END'
# The same screens in the narrow window, and some pages in Chrome.
HOME=$H node $W/ask.cjs $V 390 844 $O/narrow > $L-narrow.log 2>&1; tail -n 1 $L-narrow.log; cp $O/narrow/screens.json $L-narrow-screens.json
case $A in astrowind) LOOK="/ /about /blog";; astro-paper) LOOK=/posts/astro-paper-v5;; frigate) LOOK=/;; shadcn-vue-admin) LOOK=/marketing;; next-shadcn-admin) LOOK="/dashboard/default /dashboard/default-v1";; shadcn-admin) LOOK="/tasks /users";; shadcn-store) LOOK="/calendar /settings/profile";; *) LOOK=;; esac
[ -n "$LOOK" ] && { mkdir -p $T/look; CHROME=$(which google-chrome) node $W/chrome.mjs $T/look http://localhost:$P $LOOK; for r in $LOOK; do echo "route:$r" | sed 's/[^A-Za-z0-9_-]\+/_/g'; done > $T/keep; }
MORE_END
cat > $W/count.py <<'J'
import glob,json,os,shutil,sys
A,O,OUT=sys.argv[1:]
for size,d in(('1440x920',O),('390x844',O+'/narrow')):
    n=0; noted=[]
    for p in sorted(glob.glob(d+'/*.model.json')):
        n+=1; m=json.load(open(p)); m=m.get('model',m)
        w=[x.get('message','') for x in m.get('diagnostics',[]) if x.get('code')=='unproven-size']
        if w: noted.append((os.path.basename(p)[:-11],w))
    print(f'RESULT {A} {size}: {n} screens drawn, {len(noted)} with the words')
    for name,w in noted: print('   ',name,'|',' || '.join(w)[:600])
    if A=='shadcn-vue-admin':
        for p in glob.glob(d+'/*marketing*.model.json'): print('   data pictures in',os.path.basename(p),open(p).read().count('data:image'))
J
cat > $W/chrome.mjs <<'J'
// node chrome.mjs OUT BASE ROUTE…: each page of an app in Chrome at both sizes, after it is still, and where its elements are
import { spawn } from "node:child_process"; import fs from "node:fs"; import os from "node:os";
const [out, base, ...routes] = process.argv.slice(2); const dir = fs.mkdtempSync(os.tmpdir() + "/chrome-");
const b = spawn(process.env.CHROME, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${dir}`, "--no-sandbox", "--hide-scrollbars", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const ws = await new Promise((ok) => { let t = ""; b.stderr.on("data", (d) => { t += d; const m = t.match(/ws:\S+/); if (m) ok(m[0]); }); });
const sock = new WebSocket(ws); await new Promise((r) => (sock.onopen = r)); let id = 0; const wait = new Map();
sock.onmessage = (e) => { const m = JSON.parse(e.data); if (m.id) { wait.get(m.id)?.(m); wait.delete(m.id); } };
const call = (method, params = {}, sessionId) => new Promise((ok, no) => { wait.set(++id, (m) => (m.error ? no(new Error(method + m.error.message)) : ok(m.result))); sock.send(JSON.stringify({ id, method, params, sessionId })); });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const facts = `JSON.stringify([...document.querySelectorAll('[class*="@"],[class*="toc"],.toc-side nav,[class*="opacity-0"]')].map(e=>{const r=e.getBoundingClientRect(),s=getComputedStyle(e);return{tag:e.tagName,cls:e.className.toString().slice(0,140),display:s.display,dir:s.flexDirection,opacity:s.opacity,cols:s.gridTemplateColumns.slice(0,60),x:r.x|0,y:r.y|0,w:r.width|0,h:r.height|0}}))`;
for (const route of routes) for (const [width, height] of [[1440, 920], [390, 844]]) {
  const { targetId } = await call("Target.createTarget", { url: "about:blank" });
  const { sessionId: s } = await call("Target.attachToTarget", { targetId, flatten: true });
  await call("Page.enable", {}, s);
  await call("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, s);
  await call("Page.navigate", { url: base + route }, s); await sleep(+process.env.REST || 9000);
  const name = `${out}/${(route.replace(/[^\w-]+/g, "_") || "_")}-${width}`;
  fs.writeFileSync(name + ".png", Buffer.from((await call("Page.captureScreenshot", { format: "png" }, s)).data, "base64"));
  fs.writeFileSync(name + ".json", (await call("Runtime.evaluate", { expression: facts }, s)).result.value ?? "[]");
  console.log("chrome", route, width); await call("Target.closeTarget", { targetId });
}
b.kill(); await new Promise((r) => b.on("exit", r)); fs.rmSync(dir, { recursive: true, force: true }); process.exit(0);
J
cat > $W/app.sh <<'APP_END'
grab(){ find ${TMPDIR:-/tmp} -name 'asset-*' -type f 2>/dev/null | while read -r f; do cp -n "$f" "$1/" 2>/dev/null; done; true; }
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
 # The pictures and fonts of the page: the live models name them as files beside the model.
 grab $O; grab $O/narrow
 kill -- -$S -$D 2>/dev/null; fuser -k $P/tcp $V/tcp 2>/dev/null; sleep 3
 # An app without one picture says nothing: the job must not read as "equal".
 ls $O/*.model.json > /dev/null 2>&1 || { echo "RESULT $A NOT COMPARED: $v drew no screen"; tail -n 20 $L-dev.log; touch $W/bad; rm -rf $T; exit 1; }
 for m in $O/*.model.json; do [ -f "$m" ] || continue; n=$(basename $m .model.json); printf "$m\t$O/pic/$n-1440.png\t1440\t920\n"; [ -z "$MORE" ] && printf "$m\t$O/pic/$n-390.png\t390\t844\n"; done > $O/draw.txt
 for m in $O/narrow/*.model.json; do [ -f "$m" ] && printf "$m\t$O/pic/$(basename $m .model.json)-390.png\t390\t844\n"; done >> $O/draw.txt
 [ -s $O/draw.txt ] && $W/draw-$v $O/draw.txt > $L-draw.log 2>&1; echo "$A $v draw $?"
done
python3 -I $W/count.py $A $T/out-new $OUT
mkdir -p $OUT/pic/$A $OUT/models/$A/narrow; for r in $(cat $T/keep 2>/dev/null); do cp $T/out-new/$r.model.json $OUT/models/$A/; cp $T/out-new/narrow/$r.model.json $OUT/models/$A/narrow/; cp $T/out-new/pic/$r-*.png $OUT/pic/$A/; done; [ -d $T/look ] && cp -R $T/look $OUT/pic/$A/chrome
rm -rf $T
APP_END
cat > $W/viewer.mjs <<'VIEWER_END'
// node viewer.mjs OUT URL BEFORE AFTER PAGE: the web viewer at both sizes: the card, the chosen card, then a save; the save is also a video
import { spawn, execFileSync } from "node:child_process"; import fs from "node:fs"; import os from "node:os";
const [out, url, before, after, page] = process.argv.slice(2);
const dir = fs.mkdtempSync(os.tmpdir() + "/viewer-"); fs.mkdirSync(dir + "/f");
const b = spawn(process.env.CHROME, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${dir}/p`, "--no-sandbox", "--enable-unsafe-swiftshader", "--use-angle=swiftshader", "--hide-scrollbars", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const ws = await new Promise((ok) => { let t = ""; b.stderr.on("data", (d) => { t += d; const m = t.match(/ws:\S+/); if (m) ok(m[0]); }); });
const sock = new WebSocket(ws); await new Promise((r) => (sock.onopen = r)); let id = 0, frames = []; const wait = new Map();
const call = (method, params = {}, sessionId) => new Promise((ok, no) => { wait.set(++id, (m) => (m.error ? no(new Error(method + m.error.message)) : ok(m.result))); sock.send(JSON.stringify({ id, method, params, sessionId })); });
sock.onmessage = (e) => { const m = JSON.parse(e.data); if (m.id) { wait.get(m.id)?.(m); wait.delete(m.id); } else if (m.method === "Page.screencastFrame") { const f = `${dir}/f/${String(frames.length).padStart(5, "0")}.jpg`; fs.writeFileSync(f, Buffer.from(m.params.data, "base64")); frames.push([f, m.params.metadata.timestamp]); call("Page.screencastFrameAck", { sessionId: m.params.sessionId }, m.sessionId).catch(() => {}); } };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)); let bad = 0;
for (const [width, height] of [[1440, 920], [390, 844]]) {
  fs.copyFileSync(before, page); await sleep(3000);
  const { targetId } = await call("Target.createTarget", { url: "about:blank" }); const s = (await call("Target.attachToTarget", { targetId, flatten: true })).sessionId;
  await call("Page.enable", {}, s); await call("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: width < 600 }, s);
  const state = async () => JSON.parse((await call("Runtime.evaluate", { expression: "document.documentElement?.dataset.duiGpui || '{}'" }, s)).result.value ?? "{}");
  const shot = async (name) => { fs.writeFileSync(`${out}/web-${name}-${width}.png`, Buffer.from((await call("Page.captureScreenshot", { format: "png" }, s)).data, "base64")); fs.writeFileSync(`${out}/web-${name}-${width}.json`, JSON.stringify(await state(), null, 1)); };
  const live = async () => (await state()).live?.[0] ?? {};
  const until = async (what, test) => { for (let n = 0; n < 450; n++) { if (test(await state())) return; await sleep(200); } bad++; console.log("no", what, width); };
  await call("Page.navigate", { url }, s);
  await until("live picture", (v) => v.ready && v.live?.[0]?.condition === "current"); await sleep(3000);
  await shot("card");
  search: for (const fy of [0.5, 0.4, 0.3, 0.6, 0.2]) for (const fx of [0.5, 0.35, 0.65, 0.2]) {
    const x = width * fx, y = height * fy;
    for (const type of ["mousePressed", "mouseReleased"]) await call("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 }, s);
    await sleep(1200); if ((await state()).selection) { console.log("chosen at", x, y); break search; }
  }
  if (!(await state()).selection) { bad++; console.log("nothing chosen", width); }
  await sleep(2000); await shot("chosen");
  const number = (await live()).number; frames = [];
  await call("Page.startScreencast", { format: "jpeg", quality: 85, maxWidth: width, maxHeight: height }, s); await sleep(3000);
  fs.copyFileSync(after, page);
  await until("picture after the save", (v) => v.live?.[0]?.condition === "current" && v.live[0].number !== number); await sleep(4000);
  await shot("saved"); await call("Page.stopScreencast", {}, s);
  fs.writeFileSync(dir + "/l", frames.map(([f, t], i) => `file '${f}'\nduration ${((frames[i + 1]?.[1] ?? t + 2) - t).toFixed(3)}`).join("\n"));
  execFileSync("ffmpeg", ["-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", dir + "/l", "-vf", "fps=20,pad=ceil(iw/2)*2:ceil(ih/2)*2", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "24", `${out}/save-${width}.mp4`]);
  console.log("web", width, frames.length, "frames"); await call("Target.closeTarget", { targetId });
}
b.kill(); await new Promise((r) => b.on("exit", r)); fs.rmSync(dir, { recursive: true, force: true }); process.exit(bad ? 1 : 0);
VIEWER_END
cat > $W/viewers.sh <<'VIEWERS_END'
# Both viewers on one small page whose chart draws only when it knows its width: the words, their reason, and a save that ends them.
# Needs $W/dui-new, $OUT and the checkout in $R.
L=$W/look; mkdir -p $L/app $OUT/look; cd $L/app
cat > package.json <<'J'
{"name":"report","private":true,"type":"module","scripts":{"build":"vite build"},"devDependencies":{"vite":"8.3.8"}}
J
cat > main.js <<'J'
const chart = document.querySelector('.chart');
// Like a chart library: nothing is drawn until the width is known.
if (chart.getBoundingClientRect().width > 0) {
  for (const [month, height] of [['Jan', 60], ['Feb', 95], ['Mar', 80], ['Apr', 130], ['May', 150]]) {
    const bar = document.createElement('div');
    bar.className = 'bar';
    bar.style.height = `${height}px`;
    bar.textContent = month;
    chart.append(bar);
  }
}
J
page(){ cat <<H
<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Report</title><style>
body{margin:0;padding:24px;font:16px sans-serif;background:#f8fafc;color:#0f172a}h1{font-size:24px;margin:0 0 8px}p{margin:0 0 24px}
.chart{width:300px;height:180px;display:flex;align-items:flex-end;gap:10px;background:#fff;border:1px solid #cbd5e1;padding:12px}
.bar{width:48px;background:#2563eb;color:#fff;font-size:12px;text-align:center}
$1</style></head><body><h1>Sales</h1><p>Orders by month</p><div class="chart"></div><script type="module" src="/main.js"></script></body></html>
H
}
page '.chart{content-visibility:auto}' > $L/before.html; page '' > $L/after.html; cp $L/before.html index.html
npm install --ignore-scripts > $OUT/look/install.log 2>&1; cp index.html $L/x; node_modules/.bin/vite build >> $OUT/look/install.log 2>&1
mkdir -p $L/fake; echo v > $L/fake/index.html; : > $L/fake/v.wasm
P=5601 V=6601; export HOME0=$HOME; H=$L/home; mkdir -p $H
HOME=$H $W/dui-new map . > $OUT/look/map.json 2> $OUT/look/map.err; echo "look map $?"; run=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $OUT/look/map.json)
env -u CI setsid node_modules/.bin/vite --port $P --strictPort --host localhost > $OUT/look/dev.log 2>&1 < /dev/null & D=$!
curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://localhost:$P/
HOME=$H DUI_GPUI_WEB_DIR=${WEB:-$L/fake} setsid $W/dui-new serve "$run" --port $V --server http://localhost:$P > $OUT/look/serve.log 2>&1 < /dev/null & S=$!
curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://127.0.0.1:$V/
[ -n "$ASK" ] && { mkdir -p $L/a $L/b; EACH=60000 node $ASK $V 1440 920 $L/a; cp $L/after.html index.html; sleep 5; EACH=60000 node $ASK $V 1440 920 $L/b; cp $L/before.html index.html; grep -o 'unproven-size' $L/a/*.model.json | sort | uniq -c; echo after; grep -o 'unproven-size' $L/b/*.model.json | sort | uniq -c; }
[ -n "$WEB" ] && { CHROME=$(which google-chrome) node $W/viewer.mjs $OUT/look http://127.0.0.1:$V/ $L/before.html $L/after.html $L/app/index.html; echo "look web $?"; }
kill -- -$S; sleep 2; cp $L/before.html index.html
for size in "1440 920" "390 844"; do set -- $size; for when in before after; do [ -n "$DESK" ] || break; cp $L/$when.html index.html; sleep 1
 for view in overview detail; do
  HOME=$H DUI_DESKTOP_BIN=$DESK timeout 150 $W/dui-new desktop --server http://localhost:$P --view $view --screen / --theme light --width $1 --height $2 --snapshot-pictures 1 --snapshot-out $OUT/look/desktop-$when-$view-$1.png > $OUT/look/desktop-$when-$view-$1.json 2> $OUT/look/desktop-$when-$view-$1.err; echo "look desktop $when $view $1 $?"; python3 -I -c 'import json,sys;d=json.load(open(sys.argv[1]));print("   ",json.dumps(d.get("liveCard"))[:300]);print("   ",[e["label"][:120] for e in d["elements"] if "incomplete" in e["label"] or "size" in e["label"]])' $OUT/look/desktop-$when-$view-$1.json
 done; done; done
kill -- -$D; cd $R
VIEWERS_END
export W R OUT VS MORE
# Two lanes. The heavy apps are all in the first one, so that no two of them are open together.
sudo fallocate -l 12G /mnt/more.swap 2>/dev/null && sudo chmod 600 /mnt/more.swap && sudo mkswap -q /mnt/more.swap && sudo swapon /mnt/more.swap || echo "no more swap"; free -m | tail -n 2
(while :; do echo "$(date +%T) $(free -m | awk 'NR==2{print $7" MB free"} NR==3{print $3" MB swapped"}' | tr '\n' ' ')"; sleep 20; done) > $OUT/logs/memory.log 2>&1 & MEM=$!
lane(){ p=$1; shift; for a in "$@"; do bash $W/app.sh $a $p 2>&1; p=$((p+1)); done; }
lane 5480 next-shadcn-admin shadcn-store & A1=$!
lane 5490 astrowind shadcn-vue-admin & A2=$!
wait $A1 $A2; kill $MEM; echo "least free: $(sort -k2 -n $OUT/logs/memory.log | head -n 1)"
# Both viewers, on a small page. Each step says itself how it ended.
set +e; set +o pipefail
(set -e; rustup target add wasm32-unknown-unknown; T=$HOME/trunk; mkdir -p $T; curl -fsSL --retry 3 https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz -o $T/t.tgz; echo "26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  $T/t.tgz" | sha256sum -c -; tar -xzf $T/t.tgz -C $T trunk; PATH=$T:$PATH cargo run --locked -p dui-check -- gpui-web-build --viewer) > $OUT/logs/web-viewer.log 2>&1; echo "RESULT web viewer built $?"
cargo build --release --locked --manifest-path apps/desktop/Cargo.toml > $OUT/logs/desktop.log 2>&1; echo "RESULT desktop built $?"
WEB=$R/adapters/render-gpui/target/web DESK=$(ls $R/apps/desktop/target/release/dui-desktop $R/target/release/dui-desktop 2>/dev/null | head -n 1 || true); export WEB DESK; ls $WEB; ASK= bash $W/viewers.sh
df -h / | tail -n 1; [ ! -e $W/bad ] || { echo "an app was not compared"; exit 1; }
