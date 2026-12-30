APP=https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git REV=9a84df667f3b8f9e9bc5d150555f2fc83d8a5637 BASE=25d12a21e9da425853418a2bae209e7620eccf99 PAGES='/chat /dashboard/default /dashboard/default-v1 /dashboard/chat /dashboard/invoice'
D=$PWD; W=$HOME/w; mkdir -p "$W" "$OUT"
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=16777216
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers > /dev/null
( git clone -q "$APP" "$W/app"; cd "$W/app"; git checkout -q "$REV"; { if [ -f pnpm-lock.yaml ]; then npx --yes pnpm@10 install --frozen-lockfile --ignore-scripts; else npm ci --ignore-scripts --no-audit --no-fund; fi; } > "$OUT/npm.txt" 2>&1; NEXT_TELEMETRY_DISABLED=1 npx next build > "$OUT/build.txt" 2>&1; echo "app $?" ) &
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
const v=await send('Runtime.evaluate',{returnByValue:true,expression:`JSON.stringify({version:navigator.userAgent.match(/Chrome.[0-9.]+/)[0],containers:[...document.querySelectorAll('*')].filter(e=>getComputedStyle(e).containerType!='normal').map(e=>{const s=getComputedStyle(e);return [e.className.slice(0,60),e.clientWidth-parseFloat(s.paddingLeft)-parseFloat(s.paddingRight)]})})`});
fs.writeFileSync(out+'.json',v.result.result.value);const s=await send('Page.captureScreenshot',{format:'png'});fs.writeFileSync(out+'.png',Buffer.from(s.result.data,'base64'));done(0)});
J
cat > "$W/sum.py" <<'P'
import json,sys
name,model,report=sys.argv[1:]
try: r=json.load(open(report))['execution']['evidence']['layoutBridge']['rounds'][-1]
except Exception as e: print(name,'NO REPORT',repr(e),open(report).read()[-1500:]); sys.exit()
t=open(model).read()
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
cd "$D"; git checkout -q "$BASE"; cargo build --release --locked -p dui 2>&1 | tail -1; cp target/release/dui "$W/dui-before"; run before
gzip -9 -c "$W"/*-after.rep > "$OUT/reports-after.gz" || true
cat > "$W/diff.py" <<'P'
import json,sys,collections
W,n=sys.argv[1:]
def load(v):
    m=json.loads(open(f'{W}/{n}-{v}.json').read().replace(f'home-{v}','home-X')); out={}
    def walk(x):
        if isinstance(x,dict):
            if x.get('tag') and x.get('id'):
                out[x['id'].split('route')[-1]]=(x['tag'],{s['property']:json.dumps(s['value'],sort_keys=True) for s in x.get('style',[])})
            for y in x.values(): walk(y)
        elif isinstance(x,list):
            for y in x: walk(y)
    walk(m); return out
try: a,b=load('before'),load('after')
except Exception as e: print(n,'NO PAIR',repr(e)[:200]); sys.exit()
c=collections.Counter(); els=set()
for k in a.keys()&b.keys():
    for p in a[k][1].keys()|b[k][1].keys():
        if a[k][1].get(p)!=b[k][1].get(p): c[p]+=1; els.add(k)
u=lambda m:sum('nresolved' in v for _,s in m.values() for p,v in s.items() if p in('boxShadow','shadow','shadows'))
print(n,'elements',len(a),len(b),'changed',len(els),dict(c),'open shadows',u(a),u(b),flush=True)
P
for p in $PAGES; do for s in 1440x920 390x844; do python3 "$W/diff.py" "$W" "$(echo $p | tr / _)-$s"; done; done
