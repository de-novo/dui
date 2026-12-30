git fetch -q https://github.com/de-novo/dui.git 6f4a4f49290148bdb9df6245d00e6cdc2800b61c
git checkout --detach 6f4a4f49290148bdb9df6245d00e6cdc2800b61c
git rev-parse HEAD
APP=https://github.com/shadcnstore/shadcn-dashboard-landing-template.git REV=148234476980e909d85cd857f4e25ad3407c01bc BASE=3066f314d7fc51219a93bc6bdad08fc31d358a72 PAGES='/ /forgot-password'
export DUI_DRAW_BOXES=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
D=$PWD; W=$HOME/w; mkdir -p "$W" "$OUT"
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=16777216
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers python3-pil > /dev/null
( git clone -q "$APP" "$W/app"; cd "$W/app"; git checkout -q "$REV"; { if [ -f pnpm-lock.yaml ]; then npx --yes pnpm@11.28.11 install --frozen-lockfile --ignore-scripts; else npm ci --ignore-scripts --no-audit --no-fund; fi; } > "$OUT/npm.txt" 2>&1; NEXT_TELEMETRY_DISABLED=1 npx next build > "$OUT/build.txt" 2>&1; echo "app $?" ) &
A=$!
cargo build --release --locked -p dui 2>&1 | tail -2; cp target/release/dui "$W/dui-after"
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir "$W/draw" --bin draw-models 2>&1 | tail -2
wait $A || { tail -30 "$OUT/npm.txt" "$OUT/build.txt"; exit 1; }
cat > "$W/chrome.js" <<'J'
const {spawn}=require('child_process'),fs=require('fs');const [out,W,H,url]=process.argv.slice(2);
const c=spawn('google-chrome',['--headless=new','--no-first-run','--hide-scrollbars','--remote-debugging-port=0','--user-data-dir='+fs.mkdtempSync('/tmp/prof.'),'about:blank'],{stdio:['ignore','ignore','pipe']});
const done=k=>{c.kill('SIGKILL');process.exit(k)};setTimeout(()=>done(1),60000);let buf='',seen=0;
c.stderr.on('data',async d=>{buf+=d;const m=buf.match(/ws:\/\/127\.0\.0\.1:(\d+)\S+/);if(!m||seen)return;seen=1;
const t=(await(await fetch(`http://127.0.0.1:${m[1]}/json`)).json()).find(x=>x.type==='page');const ws=new WebSocket(t.webSocketDebuggerUrl);let id=0;const p={};ws.onmessage=e=>{const r=JSON.parse(e.data);if(r.id)p[r.id](r)};
const send=(method,params={})=>new Promise(r=>{p[++id]=r;ws.send(JSON.stringify({id,method,params}))});await new Promise(r=>ws.onopen=r);
await send('Emulation.setDeviceMetricsOverride',{width:+W,height:+H,deviceScaleFactor:1,mobile:false});await send('Page.navigate',{url});await new Promise(r=>setTimeout(r,5000));
const v=await send('Runtime.evaluate',{returnByValue:true,expression:`JSON.stringify({version:navigator.userAgent.match(/Chrome.[0-9.]+/)[0],filters:[...document.querySelectorAll('feDropShadow,feFlood,feDiffuseLighting,feSpecularLighting')].map(e=>[e.tagName,getComputedStyle(e).floodColor,getComputedStyle(e).lightingColor]),containers:[...document.querySelectorAll('*')].filter(e=>getComputedStyle(e).containerType!='normal').map(e=>{const s=getComputedStyle(e);return [e.className.slice(0,60),e.clientWidth-parseFloat(s.paddingLeft)-parseFloat(s.paddingRight)]})})`});
fs.writeFileSync(out+'.json',v.result.result.value);const s=await send('Page.captureScreenshot',{format:'png'});fs.writeFileSync(out+'.png',Buffer.from(s.result.data,'base64'));done(0)});
J
cat > "$W/sum.py" <<'P'
import json,sys
name,model,report=sys.argv[1:]
try: r=json.load(open(report))['execution']['evidence']['layoutBridge']['rounds'][-1]
except Exception as e: print(name,'NO REPORT',repr(e),open(report).read()[-1500:]); sys.exit()
t=open(model).read()
def inspect(n):
 if isinstance(n,list):
  for v in n:inspect(v)
 if isinstance(n,dict):
  if n.get('tag') in ('feDropShadow','feFlood','feDiffuseLighting','feSpecularLighting'):
   print(name,n['tag'],[(d.get('property'),d.get('value')) for d in n.get('style',[]) if d.get('property') in ('filterFloodColor','filterLightingColor','filterFloodOpacity')])
  for v in n.values():inspect(v)
inspect(json.loads(t))
print(name,'undecided',t.count('query container content-box'),'known',r.get('knownBoxes'),{k.split('route')[-1]:v for k,v in r['containerInlineSizes'].items()},flush=True)
P
cd "$W/app"; NEXT_TELEMETRY_DISABLED=1 npx next start -p 3111 > "$OUT/start.txt" 2>&1 & sleep 8
run() { # version
  cd "$W/app"; H=$W/home-$1; mkdir -p "$H"; HOME=$H timeout 900 "$W/dui-$1" map . > "$OUT/map-$1.json" 2> "$OUT/map-$1.txt" || tail -5 "$OUT/map-$1.txt"
  M=$(ls -t "$H"/.dui/projects/*/runs/*/source-model.json | head -1); : > "$W/list-$1"
  for p in $PAGES; do for s in 1440x920 390x844; do n=$(echo "$p" | tr / _)-$s-$1; w=${s%x*}; h=${s#*x}; k=0
    HOME=$H timeout 900 "$W/dui-$1" expand "$M" --component "next-app-router:$p#route" --width $w --height $h --out "$W/$n.json" --execute > "$W/$n.rep" 2> "$OUT/$n.err.txt" || k=$?
    echo "expand $n $k"; python3 "$W/sum.py" "$n" "$W/$n.json" "$W/$n.rep"; [ $k = 0 ] && printf '%s\t%s\t%s\t%s\n' "$W/$n.json" "$OUT/$n.png" $w $h >> "$W/list-$1"
  done; done
  cd "$(dirname "$M")"; for l in 1; do timeout 600 "$W/draw/debug/draw-models" "$W/list-$1" 2>&1 | tail -4; done
}
for p in $PAGES; do for s in "1440 920" "390 844"; do set -- $s; node "$W/chrome.js" "$OUT/$(echo $p | tr / _)-$1x$2-chrome" $1 $2 "http://localhost:3111$p" || echo "chrome $p failed"; done; done
run after
cd "$D"
failed=0
cargo test --locked -p dui-expand --test cascade inline_filter_colors > "$OUT/cascade.txt" 2>&1 || failed=1
cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml --target-dir "$W/draw" --lib unresolved_filter_colors > "$OUT/svg.txt" 2>&1 || failed=1
git show 553dd762b3b1b4fe22dcd07bdee597cdae0d67a9:adapters/render-gpui/src/svg_files.rs > adapters/render-gpui/src/svg_files.rs
cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml --target-dir "$W/draw" --lib unresolved_filter_colors_preserve > "$OUT/primitive-only.txt" 2>&1 || tail -5 "$OUT/primitive-only.txt"
git restore adapters/render-gpui/src/svg_files.rs
cargo clippy --locked -p dui-expand --all-targets -- -D warnings > "$OUT/clippy.txt" 2>&1 || failed=1
cargo test --locked -p dui --test browserless_expand_cli -- --test-threads=2 > "$OUT/browserless.txt" 2>&1 || failed=1
cd "$D"; git checkout -q "$BASE"; cargo build --release --locked -p dui 2>&1 | tail -1; cp target/release/dui "$W/dui-before"
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir "$W/draw" --bin draw-models 2>&1 | tail -4
run before
gzip -9 -c "$W"/*-after.rep > "$OUT/reports-after.gz" || true
cd "$OUT"
/usr/bin/python3 - <<'PY'
from PIL import Image,ImageChops
from pathlib import Path
for p in Path('.').glob('*-after.png'):
 a=Image.open(p).convert('RGB')
 b=Image.open(str(p).replace('-after','-before')).convert('RGB')
 d=ImageChops.difference(a,b)
 print(p,d.getbbox(),sum(v!=(0,0,0) for v in d.getdata()))
 d.save(str(p).replace('-after','-diff'))
PY
exit "$failed"
