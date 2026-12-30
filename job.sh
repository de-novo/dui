# Release build of dui and its two viewers, then pictures of public apps beside Chrome. Nothing here is a time.
set +e -uo pipefail
D=$PWD W=$HOME/work; mkdir -p $W/bin $W/frames; export CARGO_TARGET_DIR=$D/target PATH=$W/bin:$PATH FRAMES=$W/frames
echo "commit $(git rev-parse HEAD)"; df -h / | tail -1
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libvulkan1 vulkan-tools imagemagick ffmpeg fonts-noto-core fonts-noto-color-emoji > $OUT/apt.log 2>&1; echo "packages $?"
vulkaninfo --summary 2>/dev/null | grep -i deviceName
curl -fsSL --retry 3 -o $W/trunk.tgz https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz
echo "26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  $W/trunk.tgz" | sha256sum -c - && tar -xzf $W/trunk.tgz -C $W/bin trunk
npm install --prefix $W/pnpm pnpm@11 > $OUT/pnpm.log 2>&1; export PATH=$W/pnpm/node_modules/.bin:$PATH
fail(){ echo "NO RESULT: $*"; exit 5; }
get(){ local n=$1; mkdir -p $W/$n; cd $W/$n; git init -q; git fetch -q --depth 1 https://github.com/$2.git $3 && git checkout -q FETCH_HEAD || return 1; cd $W/$n/${4:-.}
 if [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci --no-audit --no-fund; fi > $OUT/$n.install 2>&1; echo "$n $3 install $?"; }
build(){ cd $D; cargo run --locked -p dui-check -- gpui-web-build --viewer > $OUT/build-web.log 2>&1; ls adapters/render-gpui/target/web/*.wasm || { tail -30 $OUT/build-web.log; fail web viewer; }
 cargo build --release --locked -p dui > $OUT/build-dui.log 2>&1 || { tail -40 $OUT/build-dui.log; fail dui; }
 cargo build --release --locked --manifest-path apps/desktop/Cargo.toml > $OUT/build-desktop.log 2>&1 || { tail -40 $OUT/build-desktop.log; fail desktop viewer; }
 ls target/release/dui target/release/dui-desktop || fail programs; echo "built"; df -h / | tail -1; }
export DUI_GPUI_WEB_DIR=$D/adapters/render-gpui/target/web; X=$D/target/release/dui
up(){ local i; for i in $(seq 120); do curl -s -m 60 -o /dev/null $1 && return 0; sleep 1; done; echo "no answer from $1"; return 1; }
cat > $W/chrome.mjs <<'JS'
// chrome.mjs KIND OUT W H URL [TARGET] [SAVE]: page | view | all
import { spawn } from "node:child_process"; import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs"; import { tmpdir } from "node:os"; import { basename } from "node:path";
const [kind, out, w, h, url, target, save] = process.argv.slice(2), W = +w, H = +h, film = `${process.env.FRAMES}/${basename(out)}`;
const chrome = spawn("google-chrome", ["--headless", "--no-sandbox", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-dev-shm-usage", "--disable-extensions", "--disable-background-networking", "--no-first-run", ...(process.env.BARS ? [] : ["--hide-scrollbars"]), "--lang=en-US", "--force-device-scale-factor=1", "--remote-debugging-port=0", `--user-data-dir=${mkdtempSync(tmpdir() + "/chrome-")}`, `--window-size=${W},${H}`, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const address = await new Promise((done) => { let text = ""; chrome.stderr.on("data", (part) => { text += part; const found = text.match(/ws:\S+/); if (found) done(found[0]); }); });
const socket = new WebSocket(address); await new Promise((done) => (socket.onopen = done));
let id = 0, frames = 0; const waiting = new Map(), start = Date.now(), times = [];
const send = (method, params = {}, sessionId) => new Promise((done) => { waiting.set(++id, done); socket.send(JSON.stringify({ id, method, params, sessionId })); });
let session; const page = (method, params) => send(method, params, session);
socket.onmessage = (event) => { const m = JSON.parse(event.data); if (m.id) { waiting.get(m.id)?.(m); waiting.delete(m.id); } else if (m.method === "Page.screencastFrame") { writeFileSync(`${film}/${String(frames++).padStart(5, "0")}.png`, Buffer.from(m.params.data, "base64")); times.push(Date.now() - start); page("Page.screencastFrameAck", { sessionId: m.params.sessionId }); } };
session = (await send("Target.attachToTarget", { targetId: (await send("Target.createTarget", { url: "about:blank" })).result.targetId, flatten: true })).result.sessionId;
await page("Page.enable"); await page("Runtime.enable"); await page("Emulation.setDeviceMetricsOverride", { width: W, height: H, deviceScaleFactor: 1, mobile: false });
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const run = async (expression) => (await page("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result?.result?.value;
const shot = async (name) => writeFileSync(name, Buffer.from((await page("Page.captureScreenshot", { format: "png" })).result.data, "base64"));
const say = (...words) => console.log("  ", kind, basename(out), ...words);
const end = async (code) => { await send("Browser.close"); process.exit(code); };
if (kind === "page") {
  await page("Page.navigate", { url });
  for (let i = 0; i < 100 && !((await run("document.body?.innerText")) || "").trim(); i++) await sleep(600);
  await sleep(5000); await shot(out + ".png"); say("scroll bar", await run("innerWidth - document.documentElement.clientWidth"));
  say(JSON.stringify((await run("document.body.innerText"))?.slice(0, 160)), "links", JSON.stringify(await run("[...document.links].map(a=>a.getAttribute('href')).slice(0,12)"))); await end(0);
}
const state = async () => { try { return JSON.parse(await run("document.querySelector('[data-dui-gpui]').getAttribute('data-dui-gpui')")) ?? {}; } catch { return {}; } };
const is = (row) => row.screen === target || row.screen === "route:" + target || row.screen === "route-template:" + target;
const row = (now) => (now.live || []).find(is);
const until = async (what, isDone, seconds) => { let now; for (let i = 0; i < seconds; i++) { now = await state(); if (isDone(now)) return now; await sleep(1000); } say("NOT REACHED:", what, JSON.stringify(row(now) ?? now.live?.slice(0, 3) ?? now).slice(0, 600)); return now; };
const key = async (name) => { for (const type of ["keyDown", "keyUp"]) await page("Input.dispatchKeyEvent", { type, key: name, code: name, windowsVirtualKeyCode: 39 }); await sleep(700); };
await page("Page.navigate", { url });
let now = await until("the list of screens", (it) => it.ready && row(it), 300);
const at = now.live?.findIndex(is) ?? -1, isPicked = (it) => JSON.stringify(it.selection ?? null).includes(process.env.PICK);
for (let i = 0; i < 90 && !isPicked((now = await state())); i++) await key("ArrowRight");
if (!isPicked(now)) say("NOT SELECTED", JSON.stringify(now.selection).slice(0, 300));
const isFine = (it) => { const r = row(it); return r && r.condition === "current" && r.painted === r.number && !it.waiting; };
now = await until("a current picture", isFine, 400); await sleep(4000); now = await state();
say("screen", at, "selected", now.selected, "inspector", now.inspectorOpen, JSON.stringify(row(now) ?? null).slice(0, 500)); await shot(out + ".png");
if (kind === "wide") {
  const press = async (k) => { for (const type of ["keyDown", "keyUp"]) await page("Input.dispatchKeyEvent", { type, key: k, code: "Key" + k.toUpperCase(), windowsVirtualKeyCode: k.toUpperCase().charCodeAt(0), ...(type === "keyDown" ? { text: k } : {}) }); await sleep(1500); };
  const wide = (it) => isFine(it) && row(it).times?.viewport?.[0] === 1440;
  await press("v"); for (let i = 0; i < 20 && (await state()).viewport?.[0] !== 1440; i++) { await sleep(3000); if (i % 5 === 4) { say("the key did nothing, the button is pressed"); await run("document.getElementById('viewport')?.click()"); } }
  say("viewport", JSON.stringify((await state()).viewport)); await until("the list at 1440", (it) => row(it), 200);
  for (let i = 0; i < 90 && !isPicked((now = await state())); i++) await key("ArrowRight");
  now = await until("a current picture at 1440", wide, 400); await sleep(3000); await shot(out + "-fitted.png");
  if (now.inspectorOpen) await press("i"); await shot(out + "-plain.png");
  for (const type of ["mousePressed", "mouseReleased"]) await page("Input.dispatchMouseEvent", { type, x: 235, y: H - 59, button: "left", clickCount: 1 });
  await sleep(4000); now = await until("the picture at 1:1", wide, 100); await shot(out + "-actual.png"); say("wide", JSON.stringify(row(now)).slice(0, 400));
}
if (kind === "all" && now.live) {
  now = await until("every screen", (it) => it.live?.every((r) => !["loading", "computing"].includes(r.condition)), 1500);
  const counts = {}; for (const r of now.live) counts[r.condition] = (counts[r.condition] || 0) + 1;
  say(now.live.length, "screens", JSON.stringify(counts)); for (const r of now.live) if (r.condition !== "current") say("  ", r.screen, r.condition, String(r.reason).slice(0, 300));
  writeFileSync(out + ".live.json", JSON.stringify(now.live, null, 1)); await sleep(3000); await shot(out + "-all.png");
}
if (save && row(await state())) {
  mkdirSync(film, { recursive: true }); await page("Page.startScreencast", { format: "png" }); await sleep(2000);
  const old = readFileSync(save, "utf8"), before = row(await state()).number;
  writeFileSync(save, 'export default function Page() {\n  return <main className="p-10 text-2xl">This page exists now</main>;\n}\n');
  await until("the saved page", (it) => isFine(it) && row(it).number !== before, 200); await sleep(5000);
  say("saved", JSON.stringify(row(await state())).slice(0, 300)); await shot(out + "-saved.png"); writeFileSync(save, old);
  await sleep(3000); await until("the old page", isFine, 200); await sleep(5000); await shot(out + "-back.png"); await page("Page.stopScreencast");
  writeFileSync(film + "/list", times.map((time, i) => `file '${String(i).padStart(5, "0")}.png'\nduration ${(((times[i + 1] ?? time + 2000) - time) / 1000).toFixed(3)}`).join("\n") + "\n");
}
await end(0);
JS
cat > $W/pair.py <<'PY'
# pair.py CARD CHROME W H: the picture of the card beside the one of Chrome, and how many pixels differ.
import subprocess,sys
card,chrome,w,h=sys.argv[1:]; run=lambda *a: subprocess.run(a,capture_output=True,text=True)
size=lambda f: run('identify','-format','%w %h',f).stdout.split() or ['0','0']
tall=int(h); W,H=map(int,size(card)); print('   card',W,H,'chrome',size(chrome))
raw=subprocess.run(['convert',card,'-depth','8','rgb:-'],capture_output=True).stdout; light=lambda x,y: min(raw[(y*W+x)*3:(y*W+x)*3+3])>240
best=(0,0)
for y in range(200,H-200,40):
    s=None
    for x in range(W+1):
        l=x<W and light(x,y)
        if l and s is None: s=x
        if not l and s is not None: best=max(best,(x-s,s)); s=None
wide,left=best; high=round(wide*tall/int(w)); bottom=max(y for y in range(H) if light(left+4,y))+1; print('   crop',wide,high,left,bottom-high)
cut=card.replace('.card.','.cut.'); run('convert',card,'-crop',f'{wide}x{high}+{left}+{bottom-high}','+repage','-resize',f'{w}x{tall}!',cut); card0,card=card,cut
for f,o in((card,'/tmp/a.png'),(chrome,'/tmp/b.png')): run('convert',f,'-background','white','-flatten','-crop',f'{w}x{tall}+0+0','+repage',o)
for fuzz in('0%','25%'): print('   different at',fuzz,run('compare','-metric','AE','-fuzz',fuzz,'/tmp/a.png','/tmp/b.png','null:').stderr,'of',int(w)*tall)
run('convert','/tmp/a.png','/tmp/b.png','+append',card0.replace('.card.','.pair.'))
PY
cat > $W/frame.py <<'PY'
# frame.py VIEWER CHROME OUT: the page inside the orange frame of the selected card, beside Chrome.
import subprocess,sys
view,chrome,out=sys.argv[1:]; run=lambda *a: subprocess.run(a,capture_output=True,text=True)
W,H=map(int,run('identify','-format','%w %h',view).stdout.split()); raw=subprocess.run(['convert',view,'-depth','8','rgb:-'],capture_output=True).stdout
def orange(x,y): r,g,b=raw[(y*W+x)*3:(y*W+x)*3+3]; return r>215 and 95<g<160 and b<110
rows=[y for y in range(H) if sum(orange(x,y) for x in range(0,W,4))*4>900]; cols=[x for x in range(W) if sum(orange(x,y) for y in range(0,H,4))*4>500]
print('   frame rows',rows[:3],rows[-3:],'cols',cols[:3],cols[-3:])
if rows and cols:
    x0=next((x for x in cols if x+1 not in cols),cols[0])+1; y0=next((y for y in rows if y+1 not in rows),rows[0])+1; x1=min(x for x in cols if x>x0+500); y1=min(y for y in rows if y>y0+300)
    w,h=x1-x0,y1-y0; print('   page',w,h); run('convert',view,'-crop',f'{w}x{h}+{x0}+{y0}','+repage','/tmp/a.png')
    run('convert','/tmp/a.png',chrome,'+append',out)
PY
cat > $W/models.mjs <<'JS'
// models.mjs BASE OUT FILE: the font reasons of all screens after the first load, after a save and after it was taken back.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs"; const [base, out, file] = process.argv.slice(2), sleep = (s) => new Promise((d) => setTimeout(d, s * 1000)); mkdirSync(out, { recursive: true });
const key = (await (await fetch(base + "/archive/runs.json")).json())[0].key, live = async () => (await (await fetch(`${base}/api/live?run=${key}&screen=${encodeURIComponent("route:/unauthorized")}&width=390&height=844&viewer=first`)).json()).screens;
const settle = async (least) => { let cards, quiet = 0; await sleep(least); for (let i = 0; i < 500 && quiet < 8; i++) { cards = await live(); quiet = cards.some((c) => ["loading", "computing"].includes(c.condition)) ? 0 : quiet + 1; await sleep(1); } return cards; };
const dump = async (name, least) => { const cards = await settle(least), all = {}; let faces = 0; for (const c of cards) { if (!c.picture) continue; const m = await (await fetch(`${base}/api/live/model?number=${c.picture.number}`)).json(), f = m.documentStyle?.fontFaces ?? [], n = {}; for (const x of f) { const k = (x.screenEvidence?.status ?? "none") + " " + (x.screenEvidence?.reason ?? ""); (n[k] ??= []).push(x.family); } all[c.screen] = Object.fromEntries(Object.entries(n).map(([k, v]) => [k, [v.length, [...new Set(v)].slice(0, 6)]])); if (c.screen === "route:/unauthorized" || c.screen.includes("not-found")) writeFileSync(`${out}/${name}-${c.screen.replace(/[^a-z]+/gi, "_")}.json`, JSON.stringify(m)); if (Object.keys(n).some((k) => k.startsWith("unknown"))) faces++; }
  writeFileSync(`${out}/${name}.json`, JSON.stringify(all, null, 1)); const c = {}; for (const r of cards) c[r.condition] = (c[r.condition] || 0) + 1; console.log("  ", name, JSON.stringify(c), "screens with a face of unknown use:", faces, "of", Object.keys(all).length); console.log("    /unauthorized", JSON.stringify(all["route:/unauthorized"]).slice(0, 900)); };
await dump("first", 5); const old = readFileSync(file, "utf8"); writeFileSync(file, old.replace("Unauthorized Access", "Unauthorized Access now")); await dump("saved", 15); writeFileSync(file, old); await dump("back", 15);
JS
BASE=f0e657f52e8c55156a676f937ebbc18bade019f5
(get nsa arhamkhnz/next-shadcn-admin-dashboard 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; get paper satnaing/astro-paper 217c4e3362aa481951a6e1cc8ebde4a468f1074c && timeout 900 node_modules/.bin/astro build > $OUT/paper.build 2>&1; echo "paper build $?") & apps=$!
build; wait $apps
export NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 BROWSER=none
echo "== paper with scroll bars"; cd $W/paper; node node_modules/astro/bin/astro.mjs dev --host localhost --port 4913 > $OUT/paper.dev.log 2>&1 </dev/null & dev=$!
H=$W/home-paper; mkdir -p $H; HOME=$H timeout 900 $X map . > $OUT/paper.map.json 2>&1 </dev/null; up http://localhost:4913/; curl -s -o /dev/null http://localhost:4913/404
for size in "1440 920" "390 844"; do w=${size% *} h=${size#* }
 BARS=1 timeout 200 node $W/chrome.mjs page $OUT/paper.chrome-bars.$w $w $h http://localhost:4913/404
 HOME=$H timeout 400 $X desktop --home $H/.dui --server http://localhost:4913 --screen /404 --snapshot-pictures 1 --view detail --full-1x --card-width $w --width $((w+(w>1000?824:118))) --height $((h+240)) --snapshot-out $OUT/paper.card.$w.png > $OUT/paper.card.$w.json 2>&1 </dev/null; echo "desktop card $w exit $?"
 python3 $W/pair.py $OUT/paper.card.$w.png $OUT/paper.chrome-bars.$w.png $w $h
 for x in 0 7 8 15; do echo "   dui moved right by $x: $(compare -metric AE -fuzz 25% \( $OUT/paper.cut.$w.png -background white -flatten -crop $((w-40))x$((h-60))+0+0 +repage \) \( $OUT/paper.chrome-bars.$w.png -background white -flatten -crop $((w-40))x$((h-60))+$x+0 +repage \) null: 2>&1)"; done
done; kill $dev; wait $dev 2>/dev/null
next(){ local name=$1 bin=$2 wide=$3 H=$W/home-$1 R dev view; mkdir -p $H; cd $W/nsa; echo "== next $name"
 node node_modules/next/dist/bin/next dev -p 4162 > $OUT/$name.dev.log 2>&1 </dev/null & dev=$!
 HOME=$H timeout 900 $bin map . > $OUT/$name.map.json 2> $OUT/$name.map.err </dev/null; R=$(python3 -c "import json;print(json.load(open('$OUT/$name.map.json'))['output'])"); up http://localhost:4162/
 HOME=$H $bin serve $R --port 4262 --server http://localhost:4162 > $OUT/$name.serve.log 2>&1 </dev/null & view=$!; up http://127.0.0.1:4262/
 timeout 1800 node $W/models.mjs http://127.0.0.1:4262 $OUT/$name-models "$(grep -rl 'Unauthorized Access' src/app --include=*.tsx | head -1)"
 if [ -n "$wide" ]; then timeout 200 node $W/chrome.mjs page $OUT/nsa.chrome.1440 1440 920 http://localhost:4162/dashboard/mock
  PICK=not-found timeout 1500 node $W/chrome.mjs wide $OUT/nsa.wide 2400 1300 http://127.0.0.1:4262/ '/dashboard/*not-found'; python3 $W/frame.py $OUT/nsa.wide-actual.png $OUT/nsa.chrome.1440.png $OUT/nsa.wide.pair.png; fi
 kill $view $dev; wait $view $dev 2>/dev/null; git checkout -q -- src; }
next head $X yes
cp $X $W/bin/dui-head; cd $D; git fetch -q --depth 1 origin $BASE && git checkout -q -f $BASE && cargo build --release --locked -p dui > $OUT/build-main.log 2>&1 && next main $X ""; echo "main $?"
ls $OUT; echo done
