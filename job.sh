# Release build of dui and its two viewers, then pictures of public apps beside Chrome. Nothing here is a time.
# The tests of the font change, and its new test on the code without the change.
set +e -uo pipefail
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0; code=0; note(){ echo "RESULT $1: $2"; [ "$2" = 0 ] || code=1; }
npm ci --no-audit --no-fund > $OUT/npm.log 2>&1; note npm $?
cargo test --locked -p dui --test followed_page fonts_built_later -- --nocapture > $OUT/new.log 2>&1; r=$?; grep -E '^error|^test |panicked|without |assert|-->' $OUT/new.log | head -40; note "new test" $r
[ $r = 0 ] || tail -60 $OUT/new.log
cargo test --locked -p dui --bins > $OUT/bins.log 2>&1; note "unit tests" $?; grep -E '^test result|FAILED|panicked' $OUT/bins.log
cargo test --locked -p dui --test followed_page > $OUT/followed.log 2>&1; note "followed pages" $?; grep -E '^test result|FAILED|panicked' $OUT/followed.log
git fetch -q --depth 1 origin c252fd1206a2eeb2acbf57dcc9b4fd463161c37a && git checkout -q c252fd1206a2eeb2acbf57dcc9b4fd463161c37a -- crates/dui/src crates/dui-lang-typescript/src crates/dui-built-css/src && cargo test --locked -p dui --test followed_page fonts_built_later -- --nocapture > $OUT/without.log 2>&1; r=$?; grep -E '^error|^test |panicked|without |-->' $OUT/without.log | head; [ $r != 0 ] && grep -q 'test result: FAILED' $OUT/without.log; note "the new test fails without the change" $?
git checkout -q HEAD -- crates; git status --short | head -5; rm -rf target/debug; echo "tests ended with $code"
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
let revision = 0; const fonts = {}; socket.onmessage = (event) => { const m = JSON.parse(event.data); if (m.method === "Network.requestWillBeSent") revision = Math.max(revision, Number(m.params.request.url.match(/api\/live\?.*since=(\d+)/)?.[1] ?? 0)); if (m.method === "Network.responseReceived" && /asset-[0-9a-f]{64}\.(woff2?|ttf|otf)/.test(m.params.response.url)) (fonts[m.params.response.url.split("/").pop()] ??= []).push(m.params.response.status); if (m.id) { waiting.get(m.id)?.(m); waiting.delete(m.id); } else if (m.method === "Page.screencastFrame") { writeFileSync(`${film}/${String(frames++).padStart(5, "0")}.png`, Buffer.from(m.params.data, "base64")); times.push(Date.now() - start); page("Page.screencastFrameAck", { sessionId: m.params.sessionId }); } };
session = (await send("Target.attachToTarget", { targetId: (await send("Target.createTarget", { url: "about:blank" })).result.targetId, flatten: true })).result.sessionId;
await page("Page.enable"); await page("Network.enable"); await page("Runtime.enable"); await page("Emulation.setDeviceMetricsOverride", { width: W, height: H, deviceScaleFactor: 1, mobile: false });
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
if (kind === "cards" && now.live) {
  const press = async (k) => { for (const type of ["keyDown", "keyUp"]) await page("Input.dispatchKeyEvent", { type, key: k, code: "Key" + k.toUpperCase(), windowsVirtualKeyCode: k.toUpperCase().charCodeAt(0), ...(type === "keyDown" ? { text: k } : {}) }); await sleep(1500); };
  const all = (it) => it.live?.every((r) => !["loading", "computing"].includes(r.condition)), count = () => { const n = {}, c = {}; for (const r of now.live) n[r.condition] = (n[r.condition] || 0) + 1; let t = 0; for (const l of Object.values(fonts)) for (const x of l) { t++; c[x] = (c[x] || 0) + 1; } return `screens ${JSON.stringify(n)}, font files ${Object.keys(fonts).length}, font requests ${t} ${JSON.stringify(c)}, revision ${revision}, ${Math.round((Date.now() - start) / 1000)} s`; };
  now = await until("every screen", all, 900); say("all screens:", count()); await sleep(30000); now = await state(); say("30 s later:", count());
  for (const width of [390, 1440]) {
    if (width === 1440) { await press("v"); for (let i = 0; i < 20 && (await state()).viewport?.[0] !== 1440; i++) { await sleep(2000); if (i % 5 === 4) await run("document.getElementById('viewport')?.click()"); } now = await until("every screen at 1440", all, 900); say("viewport", JSON.stringify((await state()).viewport), count()); }
    for (const path of process.env.CARDS.split(" ")) {
      const name = path.split("/").pop(), mine = (it) => it.live?.find((r) => r.screen === "route:" + path), picked = (it) => JSON.stringify(it.selection ?? null).includes(path);
      for (let i = 0; i < 90 && !picked(await state()); i++) await key("ArrowRight");
      now = await until(`${path} at ${width}`, (it) => { const r = mine(it); return picked(it) && r?.condition === "current" && r.painted === r.number && r.times?.viewport?.[0] === width && !it.waiting; }, 200); if (now.inspectorOpen) await press("i");
      for (const type of ["mousePressed", "mouseReleased"]) await page("Input.dispatchMouseEvent", { type, x: 235, y: H - 59, button: "left", clickCount: 1 });
      await sleep(5000); now = await state(); await shot(`${out}.${name}.${width}.view.png`); say(width, path, mine(now)?.condition, mine(now)?.number);
    }
  }
  now = await state(); say("at the end:", count());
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
rows=[y for y in range(H) if sum(orange(x,y) for x in range(0,W,4))*4>300]; cols=[x for x in range(W) if sum(orange(x,y) for y in range(0,H,4))*4>500]
print('   frame rows',rows[:3],rows[-3:],'cols',cols[:3],cols[-3:])
if rows and cols:
    x0=next((x for x in cols if x+1 not in cols),cols[0])+1; y0=next((y for y in rows if y+1 not in rows),rows[0])+1; x1=min(x for x in cols if x>x0+300); y1=min(y for y in rows if y>y0+300)
    w,h=x1-x0,y1-y0; print('   page',w,h); run('convert',view,'-crop',f'{w}x{h}+{x0}+{y0}','+repage','/tmp/a.png')
    run('convert','/tmp/a.png',chrome,'+append',out)
PY
cat > $W/cut.py <<'PY'
# cut.py VIEW CHROME OUT W H: the page inside the orange frame of the selected card beside Chrome, and how many pixels differ.
import subprocess,sys
view,chrome,out,w,h=sys.argv[1:]; w,h=int(w),int(h); run=lambda *a: subprocess.run(a,capture_output=True,text=True)
W,H=map(int,run('identify','-format','%w %h',view).stdout.split()); raw=subprocess.run(['convert',view,'-depth','8','rgb:-'],capture_output=True).stdout
def orange(x,y): r,g,b=raw[(y*W+x)*3:(y*W+x)*3+3]; return r>215 and 95<g<160 and b<110
rows=[y for y in range(H) if sum(orange(x,y) for x in range(0,W,4))*4>w*.7]; cols=[x for x in range(W) if sum(orange(x,y) for y in range(0,H,4))*4>h*.6]
xs=[x for x in cols if cols and x>cols[0]+w*.7]
if not rows or not xs: print('   NO FRAME',view,rows[:4],cols[:4]); sys.exit()
x0=next(x for x in cols if x+1 not in cols)+1; y0=next(y for y in rows if y+1 not in rows)+1; edge=max(0,(xs[0]-x0-w)//2); print('   frame',x0,y0,'inside',xs[0]-x0,'edge',edge)
run('convert',view,'-crop',f'{w}x{h}+{x0+edge}+{y0+edge}','+repage','-background','white','-flatten','/tmp/a.png'); run('convert',chrome,'-background','white','-flatten','-crop',f'{w}x{h}+0+0','+repage','/tmp/b.png')
print('   different at 25%',run('compare','-metric','AE','-fuzz','25%','/tmp/a.png','/tmp/b.png','null:').stderr,'of',w*h); run('convert','/tmp/a.png','/tmp/b.png','+append',out)
PY
cat > $W/faces.mjs <<'JS'
// faces.mjs BASE OUT NAME SCREEN CHROME_FILES: per screen the wanted family, its faces for Latin letters, and whether the server has their files.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"; const [base, out, name, screen, files, width, height] = process.argv.slice(2); mkdirSync(`${out}/${name}-models`, { recursive: true });
const list = new URL("/archive/runs.json", base), entry = (await (await fetch(list)).json())[0], home = new URL(entry.archive ?? "", list); console.log("   archive", entry.archive);
const look = async () => (await (await fetch(`${base}/api/live?run=${entry.key}&screen=${encodeURIComponent(screen)}&width=${width}&height=${height}&viewer=faces`)).json()).screens;
let cards = await look(); for (let i = 0; i < 450 && !(cards?.length && cards.every((c) => ["current", "failed", "incomplete"].includes(c.condition))); i++) { await new Promise((d) => setTimeout(d, 2000)); cards = await look(); }
const asked = existsSync(files) ? JSON.parse(readFileSync(files, "utf8")) : {};
const has = {}, status = async (asset) => (has[asset] ??= (await fetch(new URL(asset, home))).status), rows = [], plain = (f) => f.trim().replace(/^["']|["']$/g, "");
const latin = (range) => !range || range.split(",").some((part) => { const t = part.trim().replace(/^U\+/i, ""), [a, b] = t.split("-"); return parseInt(a.replaceAll("?", "0"), 16) <= 0x61 && parseInt((b ?? a).replaceAll("?", "F"), 16) >= 0x61; });
for (const card of cards) {
  if (!card.picture) { rows.push({ screen: card.screen, condition: card.condition, reason: card.reason }); continue; }
  const sent = await (await fetch(`${base}/api/live/model?number=${card.picture.number}`)).json(), model = sent.model ?? sent, all = model.documentStyle?.fontFaces ?? [];
  const families = [...new Set((JSON.stringify(sent).match(/"property":"fontFamily","value":\{"kind":"keyword","value":"(?:[^"\\]|\\.)*"/g) ?? []).map((t) => JSON.parse("{" + t.slice(t.indexOf('"value":"')) + "}").value))], wanted = [...new Set(families.map((f) => plain(f.split(",")[0])))];
  const faces = {}; for (const family of wanted) { const own = all.filter((f) => f.family === family && latin(f.unicodeRange)); if (!own.length) { faces[family] = "no @font-face in the model"; continue; }
    faces[family] = []; for (const f of own) for (const s of f.sources) if (s.asset) faces[family].push({ use: f.screenEvidence?.status ?? "none", why: f.screenEvidence?.reason, server: await status(s.asset), viewer: asked[s.asset] ?? "not asked", path: s.path ?? s.url }); }
  rows.push({ screen: card.screen, condition: card.condition, wanted, families, faces, allFaces: all.length, remoteResources: model.executedDocument?.remoteResources?.length ?? null, remoteKinds: [...new Set((model.executedDocument?.remoteResources ?? []).map((r) => r.kind))] });
  if (["route:/unauthorized", "route:/", screen].includes(card.screen)) writeFileSync(`${out}/${name}-models/${card.screen.replace(/[^a-z]+/gi, "_")}.json`, JSON.stringify(sent));
}
writeFileSync(`${out}/${name}.faces.json`, JSON.stringify(rows, null, 1));
const good = rows.filter((r) => r.faces && r.condition === "current" && Object.values(r.faces).some((v) => typeof v !== "string") && Object.values(r.faces).every((v) => typeof v === "string" ? true : v.some((x) => x.use === "applies" && x.server === 200)) && typeof r.faces[r.wanted[0]] !== "string");
const by = {}; for (const r of rows) (by[r.condition] ??= []).push(r.screen); for (const [c, v] of Object.entries(by)) console.log(`   CONDITION ${name} ${c}: ${v.length}`, c === "current" ? "" : v.map((x) => `${x} (${String(rows.find((r) => r.screen === x).reason ?? cards.find((r) => r.screen === x)?.reason).slice(0, 160)})`).join("; "));
console.log(`   WEB FONT ${name}: ${good.length} of ${rows.filter((r) => r.condition === "current").length} current screens, ${rows.length} screens`);
const sum = {}; for (const r of rows) { const k = r.faces ? Object.entries(r.faces).map(([f, v]) => `${f}: ${typeof v === "string" ? v : v.map((x) => `${x.use}/server ${x.server}`).join(" + ")}`).join(" | ") + ` | remoteResources ${r.remoteResources === null ? "absent" : r.remoteKinds}` : r.condition; (sum[k] ??= []).push(r.screen); }
for (const [k, v] of Object.entries(sum)) console.log("   ", v.length, k, "::", v.join(" "));
JS
BASE=c252fd1206a2eeb2acbf57dcc9b4fd463161c37a
(get nsa arhamkhnz/next-shadcn-admin-dashboard 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; get store shadcnstore/shadcn-dashboard-landing-template 148234476980e909d85cd857f4e25ad3407c01bc) & apps=$!
build; wait $apps; cp $X $W/bin/dui-after; cp target/release/dui-desktop $W/bin/dui-desktop 2>/dev/null
(cd $D; git fetch -q --depth 1 origin $BASE && git checkout -q $BASE -- crates && cargo build --release --locked -p dui > $OUT/build-base.log 2>&1 && cp $X $W/bin/dui-before; echo "old code built $?"; git checkout -q HEAD -- crates)
[ -x $W/bin/dui-before ] && [ -x $W/bin/dui-after ] || fail programs
export NEXT_TELEMETRY_DISABLED=1 BROWSER=none ; SETTINGS="/settings/account /settings/connections /settings/notifications /settings/profile"
# round NAME PROGRAM APP CARDS
round(){ local name=$1 bin=$2 app=$3 H=$W/home-$1 R dev view c w h f; export CARDS=$4; local one=${4%% *}; mkdir -p $H; cd $W/$app; echo "== $name"; rm -rf .next
 node node_modules/next/dist/bin/next dev -p 4162 > $OUT/$name.dev.log 2>&1 </dev/null & dev=$!
 HOME=$H timeout 900 $bin map . > $OUT/$name.map.json 2> $OUT/$name.map.err </dev/null; R=$(python3 -c "import json;print(json.load(open('$OUT/$name.map.json'))['output'])"); echo "   font files in the run after dui map: $(find $R -name 'asset-*.woff2' | wc -l)"
 up http://localhost:4162/; ( cd $R; find . -type f | sort ) > $OUT/$name.run-before; HOME=$H $bin serve $R --port 4262 --server http://localhost:4162 > $OUT/$name.serve.log 2>&1 </dev/null & view=$!; up http://127.0.0.1:4262/
 PICK=$one timeout 2700 node $W/chrome.mjs cards $OUT/$name 2400 1300 http://127.0.0.1:4262/ $one
 for s in '390 844' '1440 920'; do timeout 1000 node $W/faces.mjs http://127.0.0.1:4262 $OUT $name-${s% *} route:$one none $s; done
 ( cd $R; find . -type f | sort ) | diff - $OUT/$name.run-before > /dev/null; echo "   files of the saved run unchanged: $?"
 for p in $CARDS; do for s in "390 844" "1440 920"; do w=${s% *} h=${s#* } c=${p##*/}; [ -f $OUT/chrome.$c.$w.png ] || timeout 200 node $W/chrome.mjs page $OUT/chrome.$c.$w $w $h http://localhost:4162$p > /dev/null; echo "   $c $w"; python3 $W/cut.py $OUT/$name.$c.$w.view.png $OUT/chrome.$c.$w.png $OUT/$name.$c.$w.pair.png $w $h; done; done
 if [ $name = after ]; then for s in "1440 920" "390 844"; do w=${s% *} h=${s#* }; cp $W/bin/dui-desktop $D/target/release/dui-desktop; cp $bin $X
  HOME=$H timeout 400 $X desktop --home $H/.dui --server http://localhost:4162 --screen /settings/account --snapshot-pictures 1 --view detail --full-1x --card-width $w --width $((w+(w>1000?824:118))) --height $((h+240)) --snapshot-out $OUT/desktop.card.$w.png > $OUT/desktop.card.$w.json 2>&1 </dev/null; echo "desktop $w exit $?"; python3 $W/pair.py $OUT/desktop.card.$w.png $OUT/chrome.account.$w.png $w $h; done; fi
 mkdir -p $W/fonts; find .next -name '*.woff2' -exec cp -n {} $W/fonts/ \;; echo "   font files in .next at the end: $(ls $W/fonts | wc -l)"; kill $view $dev; wait $view $dev 2>/dev/null; }
round after $W/bin/dui-after store "$SETTINGS"
round nsa $W/bin/dui-after nsa /unauthorized
round before $W/bin/dui-before store "$SETTINGS"
ls $OUT; for n in after before nsa; do ls $OUT/$n.*.pair.png > /dev/null 2>&1 || fail "no pictures of $n"; done; echo done; exit $code
