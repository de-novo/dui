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
const chrome = spawn("google-chrome", ["--headless", "--no-sandbox", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-dev-shm-usage", "--disable-extensions", "--disable-background-networking", "--no-first-run", "--hide-scrollbars", "--lang=en-US", "--force-device-scale-factor=1", "--remote-debugging-port=0", `--user-data-dir=${mkdtempSync(tmpdir() + "/chrome-")}`, `--window-size=${W},${H}`, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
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
  await sleep(5000); await shot(out + ".png");
  say(JSON.stringify((await run("document.body.innerText"))?.slice(0, 160)), "links", JSON.stringify(await run("[...document.links].map(a=>a.getAttribute('href')).slice(0,12)"))); await end(0);
}
const state = async () => { try { return JSON.parse(await run("document.querySelector('[data-dui-gpui]').getAttribute('data-dui-gpui')")) ?? {}; } catch { return {}; } };
const is = (row) => row.screen === target || row.screen === "route:" + target || row.screen === "route-template:" + target;
const row = (now) => (now.live || []).find(is);
const until = async (what, isDone, seconds) => { let now; for (let i = 0; i < seconds; i++) { now = await state(); if (isDone(now)) return now; await sleep(1000); } say("NOT REACHED:", what, JSON.stringify(row(now) ?? now.live?.slice(0, 3) ?? now).slice(0, 600)); return now; };
const key = async (name) => { for (const type of ["keyDown", "keyUp"]) await page("Input.dispatchKeyEvent", { type, key: name, code: name, windowsVirtualKeyCode: 39 }); await sleep(700); };
await page("Page.navigate", { url });
let now = await until("the list of screens", (it) => it.ready && row(it), 300);
const at = now.live?.findIndex(is) ?? -1; for (let i = 0; i < 90 && at >= 0 && (now = await state()).selected !== at; i++) await key("ArrowRight");
const isFine = (it) => { const r = row(it); return r && r.condition === "current" && r.painted === r.number && !it.waiting; };
now = await until("a current picture", isFine, 400); await sleep(4000); now = await state();
say("screen", at, "selected", now.selected, "inspector", now.inspectorOpen, JSON.stringify(row(now) ?? null).slice(0, 500)); await shot(out + ".png");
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
tall=min(int(h),int(size(card)[1])); print('   card',size(card),'chrome',size(chrome))
for f,o in((card,'/tmp/a.png'),(chrome,'/tmp/b.png')): run('convert',f,'-background','white','-flatten','-crop',f'{w}x{tall}+0+0','+repage',o)
for fuzz in('0%','10%'): print('   different at',fuzz,run('compare','-metric','AE','-fuzz',fuzz,'/tmp/a.png','/tmp/b.png','null:').stderr,'of',int(w)*tall)
run('convert','/tmp/a.png','/tmp/b.png','+append',card.replace('.card.','.pair.'))
PY
get memos usememos/memos 953676f08144512d293696ce1828a09d568a6a61 web & apps=$!
build; wait $apps; cd $W/memos/web; H=$W/home; mkdir -p $H
grep -n '"react-router' package.json
BROWSER=none node node_modules/vite/bin/vite.js --port 4875 --strictPort --host localhost > $OUT/dev.log 2>&1 </dev/null & dev=$!
HOME=$H timeout 900 $X map . > $OUT/map.json 2> $OUT/map.err </dev/null; echo "map $?"; tail -5 $OUT/map.err | cut -c1-600; R=$(python3 -c "import json;print(json.load(open('$OUT/map.json'))['output'])")
python3 - $H <<'PY' > $W/routes
import glob,json,sys
f=[p for p in glob.glob(sys.argv[1]+'/.dui/projects/**/source-model.json',recursive=True)]
for s in json.load(open(sorted(f)[0]))['screens']: print(s.get('route') or s.get('component'))
PY
echo "$(wc -l < $W/routes) screens in the map"; cat $W/routes | tr '\n' ' '; echo
up http://localhost:4875/; HOME=$H $X serve $R --port 4877 --server http://localhost:4875 > $OUT/serve.log 2>&1 </dev/null & view=$!; up http://127.0.0.1:4877/
for size in "1440 920" "390 844"; do w=${size% *} h=${size#* }; for route in / /explore; do n=root; [ $route = / ] || n=explore
  timeout 200 node $W/chrome.mjs page $OUT/$n.chrome.$w $w $h http://localhost:4875$route
  HOME=$H timeout 400 $X desktop --home $H/.dui --server http://localhost:4875 --screen $route --snapshot-pictures 1 --view detail --full-1x --card-width $w --width $((w+(w>1000?664:118))) --height $((h+240)) --snapshot-out $OUT/$n.card.$w.png > $OUT/$n.card.$w.json 2>&1 </dev/null; echo "desktop card $n $w exit $?"
  python3 $W/pair.py $OUT/$n.card.$w.png $OUT/$n.chrome.$w.png $w $h; done
 timeout 2700 node $W/chrome.mjs all $OUT/browser.$w $w $h http://127.0.0.1:4877/ /; done
kill $view; wait $view 2>/dev/null
echo "== dui desktop, each screen opened by itself"
while read -r route; do s=$(echo "$route" | tr -c 'a-zA-Z0-9\n' _); HOME=$H timeout 200 $X desktop --home $H/.dui --server http://localhost:4875 --screen "$route" --snapshot-pictures 1 --width 1440 --height 920 --snapshot-out $OUT/desk$s.png > $OUT/desk$s.json 2>&1 </dev/null; c=$?
 echo "$route exit $c $(python3 - $OUT/desk$s.json <<'PY'
import json,sys
t=open(sys.argv[1]).read()
try:
    d=json.loads(t[t.index('{'):]); m=(d.get('summary') or d).get('modelCards',{})
    print('painted',m.get('paintedFrom'),'of this screen',[(c['screen'],c['model'],str(c['unverified'])[:80]) for c in m.get('cards',[])][:2],'not drawn',str(m.get('unrenderable'))[:250], 'live',str(d.get('live'))[:400])
except Exception as e: print(t[-400:].replace('\n',' '))
PY
)"; done < $W/routes
kill $dev; ls $OUT; echo done; exit 0
