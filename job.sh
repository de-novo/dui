# frigate without its backend: main's connection code against this commit, one map each, pictures of the viewer
export CI=1; cd "$GITHUB_WORKSPACE" 2>/dev/null || true; R=$PWD
sudo apt-get install -y -q ffmpeg >/dev/null
mkdir -p "$HOME/w"; cd "$HOME/w"
cat > one.mjs <<'EOF_one_mjs'
// node shoot.mjs OUT URL: the viewer at both sizes, after 25 s
import { spawn } from "node:child_process"; import fs from "node:fs"; import os from "node:os";
const [out, url] = process.argv.slice(2);
const exe = process.env.CHROME; const dir = fs.mkdtempSync(os.tmpdir() + "/shoot-");
const b = spawn(exe, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${dir}`, "--no-sandbox", "--enable-unsafe-swiftshader", "--use-angle=swiftshader", "--hide-scrollbars", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const ws = await new Promise((ok) => { let t = ""; b.stderr.on("data", (d) => { t += d; const m = t.match(/ws:\S+/); if (m) ok(m[0]); }); });
const sock = new WebSocket(ws); await new Promise((r) => (sock.onopen = r)); let id = 0; const wait = new Map();
sock.onmessage = (e) => { const m = JSON.parse(e.data); if (m.id) { wait.get(m.id)?.(m); wait.delete(m.id); } };
const call = (method, params = {}, sessionId) => new Promise((ok, no) => { wait.set(++id, (m) => (m.error ? no(new Error(method + m.error.message)) : ok(m.result))); sock.send(JSON.stringify({ id, method, params, sessionId })); });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
await Promise.all([[+process.env.W, +process.env.H]].map(async ([width, height]) => {
  const { targetId } = await call("Target.createTarget", { url: "about:blank" });
  const { sessionId: s } = await call("Target.attachToTarget", { targetId, flatten: true });
  await call("Page.enable", {}, s);
  await call("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: width < 600 }, s);
  if (width < 600) await call("Emulation.setTouchEmulationEnabled", { enabled: true }, s);
  await call("Page.navigate", { url }, s);
  const state = async () => JSON.parse((await call("Runtime.evaluate", { expression: "document.documentElement?.dataset.duiGpui || '{}'" }, s)).result.value ?? "{}");
  for (let i = 0; i < 300; i++) { const v = await state(); if (v.ready && (v.cards === 0 || v.visible > 0)) break; await sleep(200); }
  await sleep(+(process.env.FILL ?? 4) * 1000);
  const shot = await call("Page.captureScreenshot", { format: "png" }, s);
  fs.writeFileSync(`${out}/${width}.png`, Buffer.from(shot.data, "base64"));
  const v = await state(); fs.writeFileSync(`${out}/${width}.json`, JSON.stringify(v, null, 1));
  console.log(width, v.ready, "cards", v.cards, "painted", v.painted, "unrenderable", v.unrenderable, v.error);
  await call("Target.closeTarget", { targetId });
}));
b.kill(); await new Promise((r) => b.on("exit", r)); fs.rmSync(dir, { recursive: true, force: true }); process.exit(0);

EOF_one_mjs
cat > video.mjs <<'EOF_video_mjs'
// node video.mjs OUT URL SECONDS WIDTH HEIGHT: frames of the viewer as fast as it paints, then an mp4
import { spawn, execFileSync } from "node:child_process"; import fs from "node:fs"; import os from "node:os";
const [out, url, secs, W, H] = process.argv.slice(2); const width = +W, height = +H;
const dir = fs.mkdtempSync(os.tmpdir() + "/video-"); fs.mkdirSync(dir + "/f");
const b = spawn(process.env.CHROME, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${dir}/p`, "--no-sandbox", "--enable-unsafe-swiftshader", "--use-angle=swiftshader", "--hide-scrollbars", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const ws = await new Promise((ok) => { let t = ""; b.stderr.on("data", (d) => { t += d; const m = t.match(/ws:\S+/); if (m) ok(m[0]); }); });
const sock = new WebSocket(ws); await new Promise((r) => (sock.onopen = r)); let id = 0; const wait = new Map(); const frames = []; let s;
const call = (method, params = {}, sessionId) => new Promise((ok, no) => { wait.set(++id, (m) => (m.error ? no(new Error(method + m.error.message)) : ok(m.result))); sock.send(JSON.stringify({ id, method, params, sessionId })); });
sock.onmessage = (e) => { const m = JSON.parse(e.data); if (m.id) { wait.get(m.id)?.(m); wait.delete(m.id); } else if (m.method === "Page.screencastFrame") { const f = `${dir}/f/${String(frames.length).padStart(5, "0")}.jpg`; fs.writeFileSync(f, Buffer.from(m.params.data, "base64")); frames.push([f, m.params.metadata.timestamp]); call("Page.screencastFrameAck", { sessionId: m.params.sessionId }, s).catch(() => {}); } };
const { targetId } = await call("Target.createTarget", { url: "about:blank" }); s = (await call("Target.attachToTarget", { targetId, flatten: true })).sessionId;
await call("Page.enable", {}, s); await call("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: width < 600 }, s);
await call("Page.startScreencast", { format: "jpeg", quality: 85, maxWidth: width, maxHeight: height }, s); await call("Page.navigate", { url }, s);
await new Promise((r) => setTimeout(r, secs * 1000)); await call("Page.stopScreencast", {}, s);
fs.writeFileSync(dir + "/l", frames.map(([f, t], i) => `file '${f}'\nduration ${((frames[i + 1]?.[1] ?? t + 1) - t).toFixed(3)}`).join("\n"));
execFileSync("ffmpeg", ["-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", dir + "/l", "-vf", "fps=20,pad=ceil(iw/2)*2:ceil(ih/2)*2", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "26", out]);
console.log(frames.length, "frames"); b.kill(); await new Promise((r) => b.on("exit", r)); fs.rmSync(dir, { recursive: true, force: true }); process.exit(0);

EOF_video_mjs
cat > look.py <<'EOF_look_py'
# look.py BASE SCREEN SECONDS FULL WORDS...: each picture of the shown card, and when all cards came to an end
import json,sys,time,re,collections,urllib.request as u,urllib.parse as q
b,S,L,FULL,W,H=sys.argv[1:7]; run=json.load(u.urlopen(b+'/archive/runs.json'))[0]['key']; t0=time.time(); since=None; now={}; last=None; made=0; end=None
while time.time()-t0<float(L):
    a={'run':run,'screen':S,'width':W,'height':H,'viewer':'m'}
    if since is not None: a['since']=since
    d=json.load(u.urlopen(b+'/api/live?'+q.urlencode(a),timeout=90)); since=d['revision']
    for c in d['screens']:
        n=(c.get('picture') or {}).get('number'); now[c['screen']]=(c['condition'],n,(c.get('reason') or '')[:120])
    k=now.get(S)
    if k and k!=last and time.time()-t0<30:
        last=k; t=''
        if k[1] is not None:
            try: t=u.urlopen(b+'/api/live/model?number=%d'%k[1],timeout=60).read().decode()
            except Exception as e: t=''
        print('  %6.2f'%(time.time()-t0),*k,'model',len(t),{w:t.count(w) for w in sys.argv[7:]},flush=True)
    p=int((time.time()-t0)//20)
    if p>made: made=p; print('   %d s'%(time.time()-t0),dict(collections.Counter(v[0] for v in now.values())),'with a picture',sum(v[1] is not None for v in now.values()),flush=True)
    if now and all(v[1] is not None or v[0]=='failed' for v in now.values()) and all(v[0] not in('loading','opening') for v in now.values()):
        end=time.time()-t0
        if FULL=='1': break
print('  END',end and round(end),dict(collections.Counter(v[0] for v in now.values())),'without a picture',[(s,v[2]) for s,v in now.items() if v[1] is None],flush=True)

EOF_look_py
W=$PWD; export CHROME=$(command -v google-chrome)
mkdir -p "$OUT/check"; W=600 H=400 FILL=0 timeout 120 node "$HOME/w/one.mjs" "$OUT/check" 'data:text/html,<html data-dui-gpui="{&quot;ready&quot;:true,&quot;cards&quot;:0}">chrome works' || true
[ -s "$OUT/check/600.png" ] || { echo "Chrome does not start"; "$CHROME" --headless=new --no-sandbox --dump-dom about:blank 2>&1 | head -20; exit 1; }
( curl -fsSL https://nodejs.org/dist/v24.24.0/node-v24.24.0-linux-x64.tar.xz | tar -xJ
  git clone -q --filter=blob:none https://github.com/blakeblackshear/frigate.git; cd frigate; git checkout -q 9e4d0a6ba192bceeb86e49c33c7bd16833b1eb0b
  cd web; PATH=$W/node-v24.24.0-linux-x64/bin:$PATH npm ci --no-audit --no-fund ) > setup.log 2>&1 & setup=$!
( mkdir trunk; cd trunk; curl -fsSL --retry 3 https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz -o t.tgz; echo '26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  t.tgz' | sha256sum -c -; tar -xzf t.tgz trunk )
export PATH=$W/trunk:$PATH; cd "$R"; git rev-parse HEAD
cargo run --locked -p dui-check -- gpui-web-build --viewer 2>&1 | tail -3
f=adapters/browserless-execute/network/live-connections.mts
cargo build --release --locked -p dui 2>&1 | tail -1; cp target/release/dui "$W/dui-short"
git checkout -q 44e89eef9 -- $f; cargo build --release --locked -p dui 2>&1 | tail -1; cp target/release/dui "$W/dui-main"; git checkout -q HEAD -- $f
cmp -s "$W/dui-main" "$W/dui-short" && { echo "same binary"; exit 1; }
wait $setup || { tail -20 "$W/setup.log"; exit 1; }
export DUI_GPUI_WEB_DIR=$R/adapters/render-gpui/target/web PATH=$W/node-v24.24.0-linux-x64/bin:$PATH; cd "$W/frigate/web"
mkdir "$W/m"; HOME=$W/m "$W/dui-short" map . > "$OUT/map.json" 2> "$OUT/map.err"; echo "map $?"
p=4810
run() { # BUILD NAME: a dev server and a viewer, in $D and $V
  p=$((p+1)); cp -a "$W/m" "$W/h-$2"; setsid node node_modules/.bin/vite --port $p --strictPort --host localhost > "$OUT/dev-$2" 2>&1 < /dev/null & D=$!
  curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://localhost:$p/
  HOME=$W/h-$2 setsid "$W/dui-$1" serve "$(ls -d "$W/h-$2"/.dui/projects/*/runs/* | tail -1)" --port $((p+100)) --server http://localhost:$p > "$OUT/serve-$2" 2>&1 < /dev/null & V=$!
  curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://127.0.0.1:$((p+100))/; }
over() { grep -c 'ws proxy error' "$OUT/dev-$1" | sed 's/^/failed connections /'; kill -TERM -- -$V -$D || true; sleep 2; }
set +e
for s in '390 844' '1440 920'; do for b in short main; do for i in 1 2 3; do n=$b-${s% *}-$i; run $b $n; echo "== $n"; mkdir "$OUT/pic-$n"
  W1=${s% *}; H1=${s#* }; W=$W1 H=$H1 FILL=100 node "$HOME/w/one.mjs" "$OUT/pic-$n" http://127.0.0.1:$((p+100))/
  timeout 30 python3 "$HOME/w/look.py" http://127.0.0.1:$((p+100)) route:/ 3 0 390 844 | grep END | tee "$OUT/end-$n"; over $n
  grep -q memory-cap "$OUT/end-$n" || break; done; done; done
for b in main short; do run $b $b-video; echo "== video $b"; node "$HOME/w/video.mjs" "$OUT/$b.mp4" http://127.0.0.1:$((p+100))/ 90 1440 920; over $b-video; done
cp "$W/dui-main" "$W/dui-short" "$OUT/"; ls -la "$OUT" "$OUT"/pic-*; [ "$(ls "$OUT"/pic-*/*.png | wc -l)" -ge 4 ] && [ -s "$OUT/main.mp4" ] && [ -s "$OUT/short.mp4" ]
