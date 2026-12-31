# Five screens of angular-realworld, signed in with made-up data: main, this commit and Chrome.
command -v compare > /dev/null || sudo apt-get install -y -q imagemagick > /dev/null
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=67108864 CARGO_PROFILE_DEV_DEBUG=0 NG_CLI_ANALYTICS=false
BASE=7426a56d84ffff00756345638622cf263a133224; D=$PWD; S=$(git rev-parse HEAD); W=$HOME/w; mkdir -p "$W"; google-chrome --version
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers > /dev/null
( set -e; git clone -q https://github.com/realworld-apps/angular-realworld-example-app.git "$W/app"; cd "$W/app"; git checkout -q a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c
  git submodule update --init --depth 1; npx -y bun@1.3.5 install --frozen-lockfile --ignore-scripts; npx ng build ) > "$OUT/app.txt" 2>&1 & A=$!
for i in 1 2 3 4 5; do git -c http.version=HTTP/1.1 fetch -q --depth 5 https://github.com/de-novo/dui.git $BASE && break; sleep 5; done
for v in "after $S" "before $BASE"; do set -- $v; git checkout -q -f "$2"; cargo build --release --locked -p dui 2>&1 | tail -1; cp target/release/dui "$W/dui-$1"
  cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir "$W/draw" --bin draw-models 2>&1 | tail -1; cp "$W/draw/debug/draw-models" "$W/draw-$1"; done
wait $A && echo "app built" || { tail -20 "$OUT/app.txt"; exit 1; }
cat > "$W/on.py" <<'T'
import json,sys
d,out=sys.argv[1:]; app='a'
P={"username":"mina","bio":"Writes about plants","image":"","following":False}
A=lambda i,s,t:{"slug":s,"title":t,"description":"A short note","body":"## "+t+"\n\nText of the note.","tagList":["plants","home"],"createdAt":"2024-12-30T10:00:00.000Z","updatedAt":"2024-12-30T10:00:00.000Z","favorited":i==0,"favoritesCount":3+i,"author":P}
L=[A(0,"first-steps","First steps on the balcony"),A(1,"watering","Watering in winter")]
R={"/user":{"user":{"email":"mina@example.test","token":"t","username":"mina","bio":P["bio"],"image":""}},"/tags":{"tags":["plants","home","winter"]},"/articles":{"articles":L,"articlesCount":2},"/articles/feed":{"articles":L,"articlesCount":2},"/articles/first-steps":{"article":L[0]},"/articles/first-steps/comments":{"comments":[{"id":1,"body":"Thank you","createdAt":"2024-12-30T11:00:00.000Z","author":P}]},"/profiles/mina":{"profile":P}}
if app=='react-admin-demo': js='localStorage.setItem("username","demo");localStorage.setItem("login","demo");'
else: js=r'''localStorage.setItem("jwtToken","t");const R=@R@;const of=u=>{const p=new URL(u,location.href).pathname.replace(/^\/api/,"");return JSON.stringify(R[p]??{errors:{}})};
window.fetch=async i=>new Response(of(String(i&&i.url||i)),{status:200,headers:{"content-type":"application/json"}});
window.XMLHttpRequest=class extends EventTarget{open(m,u){this.u=u;this.readyState=1}setRequestHeader(){}abort(){}getAllResponseHeaders(){return "content-type: application/json\r\n"}getResponseHeader(){return "application/json"}send(){setTimeout(()=>{this.readyState=4;this.status=200;this.statusText="OK";this.responseURL=new URL(this.u,location.href).href;this.response=this.responseText=of(this.u);const e=new Event("load");this.dispatchEvent(e);this.onload&&this.onload(e);this.dispatchEvent(new Event("loadend"))})}};'''.replace('@R@',json.dumps(R))
s=open(d+'/index.html').read(); i=s.lower().index('<head'); i=s.index('>',i)+1; t=(s[:i]+'<script>{'+js+'}</script>'+s[i:])

import os
for r in ['','settings','editor','article/first-steps','profile/mina']:
    os.makedirs(os.path.join(out,r),exist_ok=True); open(os.path.join(out,r,'index.html'),'w').write(t)
    # dui takes one document: a copy of the site for each address, which tells the router where it is.
    import shutil
    one=out+'-one/'+(r.replace('/','_') or 'home'); shutil.copytree(d,one)
    open(one+'/index.html','w').write(t.replace('<script>{','<script>history.replaceState(null,"","/'+r+'");{',1))
T
S=$W/site; cp -a "$W/app/dist/angular-conduit/browser" "$S"; python3 -I "$W/on.py" "$W/app/dist/angular-conduit/browser" "$S"
cat > "$W/chrome.js" <<'J'
const {spawn}=require('child_process'),fs=require('fs');const [out,W,H,url]=process.argv.slice(2);
const c=spawn('google-chrome',['--headless=new','--no-first-run','--hide-scrollbars','--remote-debugging-port=0','--user-data-dir='+fs.mkdtempSync('/tmp/prof.'),'about:blank'],{stdio:['ignore','ignore','pipe']});
const done=k=>{c.kill('SIGKILL');process.exit(k)};setTimeout(()=>done(1),60000);let buf='',seen=0;
c.stderr.on('data',async d=>{buf+=d;const m=buf.match(/ws:\/\/127\.0\.0\.1:(\d+)\S+/);if(!m||seen)return;seen=1;
const t=(await(await fetch(`http://127.0.0.1:${m[1]}/json`)).json()).find(x=>x.type==='page');const ws=new WebSocket(t.webSocketDebuggerUrl);let id=0;const p={};ws.onmessage=e=>{const r=JSON.parse(e.data);if(r.id)p[r.id](r)};
const send=(method,params={})=>new Promise(r=>{p[++id]=r;ws.send(JSON.stringify({id,method,params}))});await new Promise(r=>ws.onopen=r);
await send('Emulation.setDeviceMetricsOverride',{width:+W,height:+H,deviceScaleFactor:1,mobile:false});await send('Page.navigate',{url});await new Promise(r=>setTimeout(r,5000));
const v=await send('Runtime.evaluate',{returnByValue:true,expression:`JSON.stringify([navigator.userAgent.match(/Chrome.[0-9.]+/)[0],[...document.body.querySelectorAll('*')].map(e=>{const r=e.getBoundingClientRect();return [e.tagName.toLowerCase(),e.className&&e.className.baseVal===undefined?e.className:'',getComputedStyle(e).float,r.x,r.y,r.width,r.height]})])`});
fs.writeFileSync(out+'.json',v.result.result.value);const s=await send('Page.captureScreenshot',{format:'png'});fs.writeFileSync(out+'.png',Buffer.from(s.result.data,'base64'));done(0)});
J
( cd "$S" && python3 -m http.server 3111 > /dev/null 2>&1 & ); sleep 2
for p in / /settings/ /editor/ /article/first-steps/ /profile/mina/; do for s in "1440 920" "390 844"; do set -- $s; n=$(echo "$p" | tr -c 'a-z0-9\n' _)
  node "$W/chrome.js" "$OUT/$n-$1x$2-chrome" $1 $2 "http://127.0.0.1:3111$p" || echo "chrome $p failed"; done; done
one() { n=${NAME:-$(echo "$2" | sed 's/#route$//; s/^[^:]*://' | tr -c 'A-Za-z0-9\n' _)}-$3; w=${3%x*}; h=${3#*x}; H=$W/h-$1-$n; mkdir -p "$H"
  HOME=$H timeout 600 "$W/dui-$1" expand "$M" --component "$2" --width $w --height $h --out "$W/$n-$1.json" --execute > "$W/$n-$1.rep" 2> "$W/$n-$1.err" || { echo "expand $n $1 failed: $(tail -c 300 "$W/$n-$1.err")"; return; }
  python3 -c "import json,sys;e=json.JSONDecoder().raw_decode(open(sys.argv[1]).read())[0].get('execution') or {};print(sys.argv[2],e.get('status'),str(e.get('reason'))[:200])" "$W/$n-$1.rep" "$n-$1"
  HOME=$H "$W/dui-$1" layout-boxes "$W/$n-$1.json" --component "$2" --width $w --height $h --tree-out "$OUT/$n-$1.tree.json" > /dev/null 2> "$W/lb.err" || tail -c 300 "$W/lb.err"
  printf '%s\t%s\t%s\t%s\n' "$W/$n-$1.json" "$OUT/$n-$1.png" $w $h > "$W/$n-$1.line"; }
export -f one; export W OUT
for r in "$S"-one/*/; do n=$(basename "$r"); mkdir -p "$W/m-$n"; cd "$r"; HOME=$W/m-$n timeout 900 "$W/dui-before" map . --html-dir . --direct-only > "$OUT/map-$n.txt" 2>&1 || tail -5 "$OUT/map-$n.txt"
  export NAME=$n M=$(ls -t "$W/m-$n"/.dui/projects/*/runs/*/source-model.json | head -1); rm -f "$W"/*.line
  for s in 1440x920 390x844; do for v in before after; do echo "$v index.html#document $s"; done; done | xargs -P3 -L1 bash -c 'one "$@"' _
  cd "$(dirname "$M")"; for v in before after; do cat "$W"/*-$v.line > "$W/list"; mkdir -p "$W/hd-$v"; HOME=$W/hd-$v timeout 900 "$W/draw-$v" "$W/list" > "$OUT/draw-$n-$v.txt" 2>&1 || tail -3 "$OUT/draw-$n-$v.txt"; done; done; unset NAME
# Two other apps: one with a fieldset with a legend, one with the calendar whose own style sheet uses floats.
other() { # name repository revision
  ( set -e; git clone -q "$2" "$W/$1"; cd "$W/$1"; git checkout -q "$3"
    if [ -f pnpm-lock.yaml ]; then npx --yes pnpm@10 install --frozen-lockfile --ignore-scripts; else npm ci --ignore-scripts --no-audit --no-fund; fi; npx next build ) > "$OUT/$1.txt" 2>&1 && echo "$1 built" || { tail -5 "$OUT/$1.txt"; return; }
  rm -f "$W"/*.line; mkdir -p "$W/m-$1"; cd "$W/$1"; HOME=$W/m-$1 timeout 900 "$W/dui-before" map . > "$OUT/map-$1.txt" 2>&1 || tail -5 "$OUT/map-$1.txt"
  M=$(ls -t "$W/m-$1"/.dui/projects/*/runs/*/source-model.json | head -1); export M
  python3 -c "import json,sys;[print(s['component']) for s in json.load(open(sys.argv[1])).get('screens',[]) if 'calendar' in s['component'] or '/settings' in s['component']]" "$M" | sort -u > "$W/screens"; cat "$W/screens"
  while read -r c; do for s in 1440x920 390x844; do for v in before after; do echo "$v $c $s"; done; done; done < "$W/screens" | xargs -P3 -L1 bash -c 'one "$@"' _
  cd "$(dirname "$M")"; for v in before after; do cat "$W"/*-$v.line > "$W/list"; mkdir -p "$W/hd-$v"; HOME=$W/hd-$v timeout 900 "$W/draw-$v" "$W/list" > "$OUT/draw-$1-$v.txt" 2>&1 || tail -3 "$OUT/draw-$1-$v.txt"; done; }
export NEXT_TELEMETRY_DISABLED=1
other store https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc
other nextadmin https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637
for f in "$OUT"/*-before.png; do n=${f%-before.png}; echo "PICTURE $(basename "$n") $(compare -metric AE "$f" "$n-after.png" null: 2>&1 | head -c 80)"; done
ls "$OUT" | wc -l
