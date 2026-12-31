# All tests of dui and Clippy on this commit, then pictures of a card whose picture is not final. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; mkdir -p $OUT; set +e; all=0
[ -d node_modules ] || npm ci --no-audit --no-fund > $OUT/npm.log 2>&1
cargo test --locked -p dui --no-fail-fast > $OUT/all.log 2>&1; r=$?; echo "all exit $r"; grep -E "^test result|^test .*FAILED|^error" $OUT/all.log; grep -A3 "panicked at" $OUT/all.log | cut -c1-600 | head -60; [ $r = 0 ] || all=1
cargo clippy --locked -p dui --all-targets -- -D warnings > $OUT/clippy.log 2>&1; r=$?; echo "clippy exit $r"; [ $r = 0 ] || { all=1; tail -20 $OUT/clippy.log; }
sudo rm -rf target/debug/incremental
cat > $HOME/pictures.sh <<'PICTURES_END'
# One test of a page that logs an error, five times, and the other tests of pages that are not final. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; bad=0; mkdir -p $OUT
cargo test --locked -q -p dui --test followed_page --no-run > $OUT/build.log 2>&1 || { tail -30 $OUT/build.log; exit 1; }
set +e
one() { cargo test --locked -q -p dui --test followed_page -- $2 > $OUT/$1.log 2>&1; local c=$?; echo "$1 exit $c: $(grep 'test result' $OUT/$1.log)"; grep -A1 "\.\.\. FAILED\|--- FAILED\|panicked at" $OUT/$1.log | cut -c1-600 | head -12; return $c; }
for i in 1 2 3 4 5; do one same$i a_page_that_logs_the_same_error || bad=1; done
one unsettled unsettled || bad=1; one broken broken_while_running || bad=1
cargo test --locked -q -p dui --bin dui viewer:: > $OUT/bin.log 2>&1 || bad=1; grep "test result" $OUT/bin.log
echo "TESTS bad=$bad"; tests=$bad
# The browser viewer with a card whose picture is not final, and the same card after the next save, in a wide and in a narrow
# window. Pictures only, no times.
set +e -uo pipefail; export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_INCREMENTAL=0; fail(){ echo "NO RESULT: $*"; exit 5; }
D=$PWD W=$HOME/work; mkdir -p $W/bin $W/app $OUT; export CARGO_TARGET_DIR=$D/target PATH=$W/bin:$PATH
[ -d node_modules ] || npm ci --no-audit --no-fund > $OUT/npm.log 2>&1
curl -fsSL --retry 3 -o $W/trunk.tgz https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz
echo "26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  $W/trunk.tgz" | sha256sum -c - && tar -xzf $W/trunk.tgz -C $W/bin trunk || fail trunk
cargo run --locked -p dui-check -- gpui-web-build --viewer > $OUT/build-web.log 2>&1; ls adapters/render-gpui/target/web/*.wasm || { tail -30 $OUT/build-web.log; fail web viewer; }
cargo build --release --locked -p dui > $OUT/build-dui.log 2>&1 || { tail -40 $OUT/build-dui.log; fail dui; }
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libvulkan1 > $OUT/apt.log 2>&1
cargo build --release --locked --manifest-path apps/desktop/Cargo.toml --target-dir $D/target > $OUT/build-desktop.log 2>&1; ls target/release/dui-desktop || { tail -40 $OUT/build-desktop.log; fail dui-desktop; }
export DUI_GPUI_WEB_DIR=$D/adapters/render-gpui/target/web; X=$D/target/release/dui
cat > $W/server.py <<'P'
import http.server,os,socketserver,time
class H(http.server.BaseHTTPRequestHandler):
    def log_message(s,*a): pass
    def do_GET(s):
        p=s.path.split('?')[0]
        if p=='/events':
            s.send_response(200); s.send_header('content-type','text/event-stream'); s.end_headers(); m=os.stat('main.js').st_mtime_ns
            try:
                s.wfile.write(b': open\n\n'); s.wfile.flush()
                while True:
                    time.sleep(.2); n=os.stat('main.js').st_mtime_ns
                    if n!=m: m=n; s.wfile.write(b'data: saved\n\n')
                    else: s.wfile.write(b': wait\n\n')
                    s.wfile.flush()
            except OSError: return
        f={'/':'index.html','/main.js':'main.js'}.get(p)
        b=open(f,'rb').read() if f else b''
        s.send_response(200 if f else 404); s.send_header('content-type','text/html' if p=='/' else 'text/javascript'); s.send_header('content-length',str(len(b))); s.end_headers(); s.wfile.write(b)
class S(socketserver.ThreadingMixIn,http.server.HTTPServer): daemon_threads=True
S(('127.0.0.1',4162),H).serve_forever()
P
cd $W/app; cat > index.html <<'P'
<!doctype html><html lang="en"><head><title>Orders</title><style>body{margin:0;font:16px/1.5 sans-serif;color:#1f2937;background:#f8fafc}header{padding:16px 24px;background:#fff;border-bottom:1px solid #e2e8f0}main{padding:24px}.row{background:#fff;border:1px solid #e2e8f0;border-radius:8px;padding:12px 16px;margin-bottom:12px}.bar{background:#93c5fd;border-radius:4px}</style></head><body><header><b>Orders</b></header><main><div class="row">Invoice 1042, paid</div><div class="row">Invoice 1043, open</div></main><script type="module" src="/main.js"></script></body></html>
P
# Asks for COUNT sizes. After too many the late box never has the size that the page was told.
page(){ cat <<P
new EventSource('/events').onmessage = () => location.reload();
const main = document.querySelector('main'), box = document.createElement('div');
box.className = 'row'; box.textContent = '$2'; main.append(box);
let sum = 0;
for (let width = 201; width <= 200 + $1; width += 1) { box.style.width = \`\${width}px\`; sum += box.getBoundingClientRect().width; }
box.title = \`\${sum}\`;
const late = document.createElement('div'); late.className = 'bar'; late.style.cssText = 'width:150px;height:30px'; main.append(late);
late.style.width = \`\${(late.getBoundingClientRect().width || 150) + $3}px\`;
P
}
page 200 'Chart of the week' 10 > main.js; git init -q; git add .; git -c user.name=t -c user.email=t@example.com commit -qm app
cat > $W/view.mjs <<'JS'
import { spawn } from "node:child_process"; import { mkdtempSync, writeFileSync } from "node:fs"; import { tmpdir } from "node:os";
const [out, w, h, wanted] = process.argv.slice(2), W = +w, H = +h;
const chrome = spawn("google-chrome", ["--headless", "--no-sandbox", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-dev-shm-usage", "--disable-extensions", "--disable-background-networking", "--no-first-run", "--hide-scrollbars", "--lang=en-US", "--remote-debugging-port=0", `--user-data-dir=${mkdtempSync(tmpdir() + "/chrome-")}`, `--window-size=${W},${H}`, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const address = await new Promise((done) => { let text = ""; chrome.stderr.on("data", (part) => { text += part; const found = text.match(/ws:\S+/); if (found) done(found[0]); }); });
const socket = new WebSocket(address); await new Promise((done) => (socket.onopen = done));
let id = 0; const waiting = new Map(); socket.onmessage = (event) => { const m = JSON.parse(event.data); waiting.get(m.id)?.(m); waiting.delete(m.id); };
const send = (method, params = {}, sessionId) => new Promise((done) => { waiting.set(++id, done); socket.send(JSON.stringify({ id, method, params, sessionId })); });
const session = (await send("Target.attachToTarget", { targetId: (await send("Target.createTarget", { url: "about:blank" })).result.targetId, flatten: true })).result.sessionId;
const page = (method, params) => send(method, params, session), sleep = (ms) => new Promise((done) => setTimeout(done, ms));
await page("Page.enable"); await page("Runtime.enable"); await page("Emulation.setDeviceMetricsOverride", { width: W, height: H, deviceScaleFactor: 1, mobile: false });
const run = async (expression) => (await page("Runtime.evaluate", { expression, returnByValue: true })).result?.result?.value;
const shot = async (name) => writeFileSync(name, Buffer.from((await page("Page.captureScreenshot", { format: "png" })).result.data, "base64"));
const state = async () => { try { return JSON.parse(await run("document.querySelector('[data-dui-gpui]').getAttribute('data-dui-gpui')")) ?? {}; } catch { return {}; } };
const press = async (k) => { for (const type of ["keyDown", "keyUp"]) await page("Input.dispatchKeyEvent", { type, key: k, code: "Key" + k.toUpperCase(), windowsVirtualKeyCode: k.toUpperCase().charCodeAt(0), ...(type === "keyDown" ? { text: k } : {}) }); await sleep(2000); };
await page("Page.navigate", { url: "http://127.0.0.1:4262/" });
let now, r, ok = false; for (let i = 0; i < 240 && !ok; i++) { await sleep(1000); now = await state(); r = now.live?.[0]; ok = r?.condition === wanted && r.painted === r.number && !now.waiting; }
await sleep(5000); now = await state(); r = now.live?.[0]; await shot(out + ".png"); console.log(ok ? "  " : "  NOT REACHED", wanted, W, JSON.stringify(r ?? now).slice(0, 700));
console.log("   inspector", now.inspectorOpen, "wider than the window", await run("document.documentElement.scrollWidth > innerWidth")); await press("i"); await shot(out + "-i.png");
await send("Browser.close"); process.exit(ok ? 0 : 1);
JS
export HOME=$W/home; mkdir -p $HOME; python3 $W/server.py & S=$!; bad=0
$X map . > $OUT/map.json 2> $OUT/map.err; R=$(python3 -c "import json;print(json.load(open('$OUT/map.json'))['output'])"); $X serve $R --port 4262 --server http://127.0.0.1:4162 > $OUT/serve.log 2>&1 & V=$!
for i in $(seq 60); do curl -s -o /dev/null http://127.0.0.1:4262/ && break; sleep 1; done
for s in '1440 920' '390 844'; do timeout 400 node $W/view.mjs $OUT/not-final.${s% *} $s failed || bad=1; done
for s in '1440 920' '390 844'; do w=${s% *}; timeout 400 $X desktop --home $HOME/.dui --server http://127.0.0.1:4162 --screen / --snapshot-pictures 1 --width $w --height ${s#* } --snapshot-out $OUT/desktop.not-final.$w.png > $OUT/desktop.not-final.$w.json 2>&1 < /dev/null; echo "desktop not-final $w exit $?"; python3 -c "import json,sys;d=json.load(open('$OUT/desktop.not-final.$w.json'));print([(r.get('condition'),r.get('reason'),r.get('painted')) for r in d.get('live') or d.get('summary',{}).get('live') or []])" 2>&1 | tail -1 | cut -c1-500; done
page 3 'Chart of the week' 0 > main.js; sleep 5
for s in '1440 920' '390 844'; do timeout 400 node $W/view.mjs $OUT/saved.${s% *} $s current || bad=1; done
for s in '1440 920' '390 844'; do w=${s% *}; timeout 400 $X desktop --home $HOME/.dui --server http://127.0.0.1:4162 --screen / --snapshot-pictures 1 --width $w --height ${s#* } --snapshot-out $OUT/desktop.saved.$w.png > $OUT/desktop.saved.$w.json 2>&1 < /dev/null; echo "desktop saved $w exit $?"; python3 -c "import json,sys;d=json.load(open('$OUT/desktop.saved.$w.json'));print([(r.get('condition'),r.get('reason'),r.get('painted')) for r in d.get('live') or d.get('summary',{}).get('live') or []])" 2>&1 | tail -1 | cut -c1-500; done
# The film: the page is final, a save makes its sizes disagree, the notice appears, the next save ends it.
sed '/^let now, r, ok = false;/,$d' $W/view.mjs > $W/film.mjs
cat >> $W/film.mjs <<'JS'
const { copyFileSync, mkdirSync } = await import("node:fs"); mkdirSync(out);
const began = Date.now(), frames = []; let filming = true;
const camera = (async () => { while (filming) { const at = Date.now() - began, name = `${String(frames.length).padStart(5, "0")}.jpg`; writeFileSync(`${out}/${name}`, Buffer.from((await page("Page.captureScreenshot", { format: "jpeg", quality: 90 })).result.data, "base64")); frames.push([name, at]); await sleep(100); } })();
const until = async (condition) => { for (let i = 0; i < 480; i++) { const now = await state(), r = now.live?.[0]; if (r?.condition === condition && r.painted === r.number && !now.waiting) return true; await sleep(500); } return false; };
let good = await until("current"); await sleep(3000);
for (const [file, condition] of [["bad.js", "failed"], ["good.js", "current"]]) { copyFileSync(`${wanted}/${file}`, `${wanted}/main.js.new`); (await import("node:fs")).renameSync(`${wanted}/main.js.new`, "main.js"); console.log("   saved", file, Date.now() - began); good = (await until(condition)) && good; console.log("   ", condition, good, Date.now() - began); await sleep(4000); }
filming = false; await camera;
writeFileSync(`${out}/list.txt`, frames.map(([name, at], i) => `file '${name}'\nduration ${(((frames[i + 1]?.[1] ?? at + 500) - at) / 1000).toFixed(3)}\n`).join("") + `file '${frames.at(-1)[0]}'\n`);
await send("Browser.close"); process.exit(good ? 0 : 1);
JS
mkdir -p $W/versions; page 200 'Chart of the week' 10 > $W/versions/bad.js; page 3 'Chart of the week' 0 > $W/versions/good.js
command -v ffmpeg > /dev/null || sudo apt-get install -y -q --no-install-recommends ffmpeg > $OUT/ffmpeg.log 2>&1
for s in '1440 920' '390 844'; do w=${s% *}; timeout 600 node $W/film.mjs $W/film$w $s $W/versions || bad=1; ffmpeg -loglevel error -y -f concat -safe 0 -i $W/film$w/list.txt -vf fps=10,format=yuv420p -c:v libx264 -crf 23 -movflags +faststart $OUT/film.$w.mp4 || bad=1; done; ls -la $OUT/*.mp4
kill $V $S; ls $OUT/*.png; echo "END bad=$bad"; [ $tests = 0 ] || exit 1; exit $bad
PICTURES_END
bash $HOME/pictures.sh; r=$?; echo "pictures exit $r"; [ $r = 0 ] || all=1
echo "END all=$all"; exit $all
