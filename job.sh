# The ten apps in three builds: main, thin bars of 10px, and that plus the empty strip. Chrome beside them.
set +e; set -o pipefail
THIN=c57f8e0d8cda5c0f5c8f874593f427004f48182e STRIP=f25943b630da669e9483589f44b14b1c281099ff BASE=04e8b3f7727c51921d65f952116eab50e7069fc5
export NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false npm_config_fund=false npm_config_audit=false COREPACK_ENABLE_STRICT=0
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=16777216
D=$PWD W=$HOME/w-bars STOP=9999999999; rm -rf "$HOME/w-bars"; mkdir -p "$W/bin" "$OUT/logs" "$OUT/cells" "$OUT/pictures"
sudo apt-get update -qq; sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers python3-pil git curl > /dev/null
command -v google-chrome > /dev/null || { curl -fsSL -o /tmp/chrome.deb https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb; sudo apt-get install -y -q /tmp/chrome.deb > /dev/null; }; google-chrome --version
git fetch -q --depth=400 https://github.com/de-novo/dui.git "$BASE" "$THIN" "$STRIP"
builds() {
  git checkout -q "$BASE" && cargo build --release --locked -p dui && cp target/release/dui "$W/bin/dui-main" || return 1
  cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir "$W/draw" --bin draw-models && cp "$W/draw/debug/draw-models" "$W/bin/draw-main" || return 1
  git checkout -q "$THIN" && cargo build --release --locked -p dui && cp target/release/dui "$W/bin/dui-thin" || return 1
  cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir "$W/draw" --bin draw-models && cp "$W/draw/debug/draw-models" "$W/bin/draw-thin" || return 1
  git -c user.name=t -c user.email=t@example.invalid merge -q --no-edit "$STRIP" && cargo build --release --locked -p dui && cp target/release/dui "$W/bin/dui-strip" || return 1
  cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir "$W/draw" --bin draw-models && cp "$W/draw/debug/draw-models" "$W/bin/draw-strip" || return 1
  cargo build --release --locked -p dui-check --example gpui-pictures
}
pn(){ npx -y pnpm@$1 "${@:2}"; }; export -f pn
app(){ ( set -e; git init -q "$W/$1"; cd "$W/$1"; git fetch -q --depth=1 "https://github.com/$2.git" "$3"; git checkout -q FETCH_HEAD; cd "$4"; bash -ec "$5"; export PATH=$PWD/node_modules/.bin:$PATH; bash -ec "$6" ) > "$OUT/logs/$1-build.txt" 2>&1; echo "app $1 $?"; }
one(){ case $1 in
large-router) mkdir -p "$W/$1"; git -C "$D" archive "$BASE" fixtures/large-router | tar x -C "$W/$1" --strip-components=2; ( cd "$W/$1" && npm ci && node_modules/.bin/vite build ) > "$OUT/logs/$1-build.txt" 2>&1; echo "app $1 $?";;
shadcn-admin) app $1 satnaing/shadcn-admin e16c87f213a5ba5e45964e9b67c792105ec74d26 . "pn 10.33.2 install --frozen-lockfile" "vite build";;
shadcn-vue-admin) app $1 Whbbit1999/shadcn-vue-admin 8979c8e0b454b72071dde2d5d304e917ac142234 . "pn 11.28.11 install --frozen-lockfile" "vite build";;
memos) app $1 usememos/memos 953676f08144512d293696ce1828a09d568a6a61 web "pn 11.0.1 install --frozen-lockfile" "vite build";;
frigate) app $1 blakeblackshear/frigate 9e4d0a6ba192bceeb86e49c33c7bd16833b1eb0b web "npm ci" "vite build --base=/";;
angular-realworld) app $1 realworld-apps/angular-realworld-example-app a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c . "git submodule update --init --depth 1; npm ci" "ng build";;
astrowind) app $1 onwidget/astrowind 14e1a691f80548dcc36370847b1a02c0d0b12821 . "npm ci" "astro build";;
astro-paper) app $1 satnaing/astro-paper 217c4e3362aa481951a6e1cc8ebde4a468f1074c . "pn 10.33.2 install --frozen-lockfile" "astro build && pagefind --site dist";;
next-shadcn-admin) app $1 arhamkhnz/next-shadcn-admin-dashboard 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637 . "npm ci" "next build";;
shadcn-store) app $1 shadcnstore/shadcn-dashboard-landing-template 148234476980e909d85cd857f4e25ad3407c01bc . "pn 10.33.2 install --frozen-lockfile" "next build";;
esac; }
APPS="shadcn-admin memos frigate shadcn-store next-shadcn-admin"
( for a in $APPS; do one $a; done ) & A=$!
builds > "$OUT/logs/builds.txt" 2>&1 || { tail -40 "$OUT/logs/builds.txt"; exit 1; }
wait $A; echo "builds done $(date +%T)"
cat > "$W/chrome.js" <<'J'
const {spawn}=require('child_process'),fs=require('fs');const [out,W,H,url]=process.argv.slice(2);
const c=spawn('google-chrome',['--headless=new','--no-sandbox','--no-first-run','--remote-debugging-port=0','--user-data-dir='+fs.mkdtempSync('/tmp/prof.'),'about:blank'],{stdio:['ignore','ignore','pipe']});
const done=k=>{c.kill('SIGKILL');process.exit(k)};setTimeout(()=>done(1),60000);let buf='',seen=0;
c.stderr.on('data',async d=>{buf+=d;const m=buf.match(/ws:\/\/127\.0\.0\.1:(\d+)\S+/);if(!m||seen)return;seen=1;
const t=(await(await fetch(`http://127.0.0.1:${m[1]}/json`)).json()).find(x=>x.type==='page');const ws=new WebSocket(t.webSocketDebuggerUrl);let id=0;const p={};ws.onmessage=e=>{const r=JSON.parse(e.data);if(r.id)p[r.id](r)};
const send=(method,params={})=>new Promise(r=>{p[++id]=r;ws.send(JSON.stringify({id,method,params}))});await new Promise(r=>ws.onopen=r);
await send('Emulation.setDeviceMetricsOverride',{width:+W,height:+H,deviceScaleFactor:1,mobile:false});await send('Page.navigate',{url});await new Promise(r=>setTimeout(r,5000));
const v=await send('Runtime.evaluate',{returnByValue:true,expression:`JSON.stringify({version:navigator.userAgent.match(/Chrome.[0-9.]+/)[0],page:[innerWidth,document.documentElement.clientWidth,getComputedStyle(document.documentElement).scrollbarWidth],bars:[...document.querySelectorAll('*')].filter(e=>e!==document.documentElement&&e instanceof HTMLElement).map(e=>{const s=getComputedStyle(e),x=e.offsetWidth-e.clientWidth-parseFloat(s.borderLeftWidth)-parseFloat(s.borderRightWidth),y=e.offsetHeight-e.clientHeight-parseFloat(s.borderTopWidth)-parseFloat(s.borderBottomWidth),r=e.getBoundingClientRect();return e.clientWidth&&s.display!=='inline'&&(s.overflowX!=='visible'||s.overflowY!=='visible')&&(x>1||y>1)?[e.tagName,String(e.className).slice(0,60),s.scrollbarWidth,x,y,r.x,r.y,r.width,r.height]:0}).filter(Boolean)})`});
fs.writeFileSync(out+'.json',v.result.result.value);const s=await send('Page.captureScreenshot',{format:'png'});fs.writeFileSync(out+'.png',Buffer.from(s.result.data,'base64'));done(0)});
J
cat > "$W/serve.js" <<'J'
const http=require('http'),fs=require('fs'),path=require('path');const [root,port]=process.argv.slice(2);
const types={'.html':'text/html','.js':'text/javascript','.mjs':'text/javascript','.css':'text/css','.svg':'image/svg+xml','.json':'application/json','.woff2':'font/woff2'};
http.createServer((q,r)=>{const p=path.join(root,path.normalize(decodeURIComponent(q.url.split('?')[0])));const f=[p,path.join(p,'index.html'),p+'.html',path.join(root,'index.html')].find(x=>fs.existsSync(x)&&fs.statSync(x).isFile());
r.writeHead(200,{'content-type':types[path.extname(f)]||'application/octet-stream'});fs.createReadStream(f).pipe(r)}).listen(+port)
J
cat > "$W/pick.py" <<'P'
import json,sys
m=json.load(open(sys.argv[1])); seen={}
for s in m['screens']:
    r=s.get('route')
    if isinstance(r,str) and r.startswith('/') and not any(c in r for c in ':[*${'): seen.setdefault(r.rstrip('/') or '/',s['component'])
k=sorted(seen,key=lambda r:(r!='/',r)); n=int(sys.argv[2]); step=max(1,len(k)/n)
for i in range(min(n,len(k))): r=k[int(i*step)]; print(r+'\t'+seen[r])
P
# Small pages: which side a bar takes with both-edges, and a strip beside a horizontal bar.
cat > "$W/edges.html" <<'H'
<!doctype html><meta charset=utf-8><style>body{margin:0}.b{position:absolute;top:10px;width:120px;height:100px;overflow:auto;background:#a5d6a7}i{display:block}</style><body>
<div class=b style="left:10px;scrollbar-gutter:stable both-edges"><i style="height:400px"></i></div><div class=b dir=rtl style="left:150px;scrollbar-gutter:stable both-edges"><i style="height:400px"></i></div>
<div class=b style="left:290px;scrollbar-gutter:stable"><i style="width:400px;height:10px"></i></div><div class=b style="left:430px;overflow-y:scroll;overflow-x:auto"><i style="width:400px;height:10px"></i></div>
<div class=b style="left:570px;scrollbar-gutter:stable;overflow-x:scroll"><i style="height:10px"></i></div>
H
node "$W/chrome.js" "$OUT/edges-chrome" 720 140 "file://$W/edges.html"
C=""; for c in stable "stable both-edges" inherit token auto; do ( target/release/examples/gpui-pictures cells --tool "$W/bin/draw-strip" --out "$OUT/cells/${c// /-}" --cell "style.scrollbarGutter=$c" > "$OUT/cells/${c// /-}.txt" 2>&1; echo "cell $c $?"; tail -3 "$OUT/cells/${c// /-}.txt" ); done
folder() { case $1 in memos|frigate) echo "$W/$1/web";; *) echo "$W/$1";; esac; }
work() { # app port
  local a=$1 port=$2 F H M v s n k; F=$(folder $a); cd "$F" || return
  if [ -d .next ]; then PORT=$port setsid npx next start -p $port > "$OUT/logs/$a-serve.txt" 2>&1 & else R=$(dirname "$(find dist -maxdepth 4 -name index.html | awk '{print length, $0}' | sort -n | head -1 | cut -d' ' -f2-)"); setsid node "$W/serve.js" "$F/$R" $port > "$OUT/logs/$a-serve.txt" 2>&1 & fi
  local server=$!
  H=$W/home-$a; mkdir -p "$H"; HOME=$H timeout 900 "$W/bin/dui-main" map . > "$OUT/logs/$a-map.json" 2> "$OUT/logs/$a-map.txt" || tail -3 "$OUT/logs/$a-map.txt"
  M=$(ls -t "$H"/.dui/projects/*/runs/*/source-model.json | head -1); python3 -I "$W/pick.py" "$M" $([ $a = shadcn-admin ] && echo 8 || echo 4) > "$W/$a-routes"; echo "$a pages: $(cut -f1 "$W/$a-routes" | tr '\n' ' ')"
  local sizes="1440x920 390x844"; [ $a = memos ] && sizes="$sizes 1440x300 390x300"
  for v in main thin strip; do : > "$W/$a-list-$v"; done
  while IFS=$'\t' read -r p c; do [ "$(date +%s)" -lt "$STOP" ] || { echo "$a $p left out: no time"; continue; }; for s in $sizes; do n=$a$(echo "$p" | tr / _)-$s
    node "$W/chrome.js" "$OUT/pictures/$n-chrome" ${s%x*} ${s#*x} "http://localhost:$port$p" || echo "chrome $n failed"
    for v in main thin strip; do k=0; HOME=$H timeout 600 "$W/bin/dui-$v" expand "$M" --component "$c" --width ${s%x*} --height ${s#*x} --out "$W/$n-$v.json" --execute > "$W/$n-$v.rep" 2> "$W/$n-$v.err" < /dev/null || k=$?
      if [ $k = 0 ]; then printf '%s\t%s\t%s\t%s\n' "$W/$n-$v.json" "$OUT/pictures/$n-$v.png" ${s%x*} ${s#*x} >> "$W/$a-list-$v"; else echo "expand $n $v $k $(tail -c 200 "$W/$n-$v.err")"; fi
    done; done; done < "$W/$a-routes"
  kill -- -$server
  for v in main thin strip; do ( cd "$(dirname "$M")" && timeout 900 "$W/bin/draw-$v" "$W/$a-list-$v" > "$OUT/logs/$a-draw-$v.txt" 2>&1; echo "draw $a $v $?" ); done
}
export -f work folder; export W OUT STOP; n=0
for a in $APPS; do n=$((n+1)); echo "$a $((4870+n))"; done | xargs -P 3 -L 1 bash -c 'work "$0" "$1"'
cd "$OUT"; gzip -9 logs/*-draw-*.txt logs/*-map.json
/usr/bin/python3 - > summary.txt <<'PY'
from PIL import Image,ImageChops
from pathlib import Path
import json
def diff(a,b,limit=24):
    if a.size!=b.size: return 'sizes'
    return sum(max(v)>limit for v in ImageChops.difference(a,b).getdata())
P=Path('pictures'); same=0; rows=0
for p in sorted(P.glob('*-main.png')):
    key=str(p)[:-9]; load=lambda v: Image.open(key+'-'+v+'.png').convert('RGB')
    try: m,t,s=load('main'),load('thin'),load('strip')
    except OSError as e: print(key,'missing',e); continue
    rows+=1; mt,ts=diff(m,t,0),diff(t,s,0)
    f={}
    try: c=load('chrome'); f=json.load(open(key+'-chrome.json')); far=[diff(x,c) for x in (m,t,s)]
    except OSError: far=['no chrome']
    if not mt and not ts:
        same+=1
        for v in ('main','thin','strip'): Path(key+'-'+v+'.png').unlink()
        if key.split('/')[1].startswith(('shadcn-admin','memos')) or f.get('bars'): print(key,'same | page',f.get('page'),'| bars',[x[:5] for x in f.get('bars',[])])
        else: Path(key+'-chrome.png').unlink(missing_ok=True)
        continue
    print(key,'| thin changes',mt,'| strip changes',ts,'| away from Chrome: main, thin, strip',far,'| page',f.get('page'),'| bars',[x[:5] for x in f.get('bars',[])])
print('pages compared',rows,'same in all builds',same)
PY
cat summary.txt; [ "$(tail -1 summary.txt | awk '{print $3}')" -ge 20 ]; r=$?; rm -rf "$W"; exit $r
