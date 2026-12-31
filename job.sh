# Routes of public apps on both documents of the worker. What comes back is the list of differences.
trap 'c=$?; j=$(jobs -p); [ -z "$j" ] || kill $j 2>/dev/null; exit $c' EXIT
export NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false npm_config_fund=false npm_config_audit=false COREPACK_ENABLE_STRICT=0 DUI_SKIP_CANVAS=1 npm_config_manage_package_manager_versions=false PNPM_CONFIG_MANAGE_PACKAGE_MANAGER_VERSIONS=false CARGO_PROFILE_DEV_DEBUG=0
APPS="react-admin-demo"; R=$PWD; W=$HOME/apps; export B=$HOME/r; export O=$B/run; mkdir -p $W $B/dist $O/w $O/h $OUT/logs; echo "head $(git rev-parse HEAD)"; nproc
cat > $B/routes.tsv <<'T'
n0	react-admin-demo	/#/		on.html	plain
n1	react-admin-demo	/#/orders		on.html	plain
n2	react-admin-demo	/#/products		on.html	plain
n3	react-admin-demo	/#/customers		on.html	plain
T
cat > $B/srv.mjs <<'T'
// srv.mjs DIR PORT: a built static site at clean addresses
import http from 'node:http';import fs from 'node:fs';import path from 'node:path';
const [,,dir,port]=process.argv,T={'.html':'text/html; charset=utf-8','.js':'text/javascript','.css':'text/css','.svg':'image/svg+xml','.png':'image/png','.woff2':'font/woff2','.json':'application/json','.txt':'text/x-component'};
http.createServer((q,s)=>{const p=path.normalize(decodeURIComponent(new URL(q.url,'http://x').pathname));for(const f of [p,p+'.html',path.join(p,'index.html')]){const a=path.join(dir,f);if(fs.existsSync(a)&&fs.statSync(a).isFile()){s.writeHead(200,{'content-type':T[path.extname(a)]??'application/octet-stream'});let b=fs.readFileSync(a);if(process.env.INJ&&f.endsWith('.html')){const t=b.toString(),i=t.match(/<head[^>]*>/);b=t.slice(0,i.index+i[0].length)+fs.readFileSync(process.env.INJ,'utf8')+t.slice(i.index+i[0].length)}return s.end(b)}}s.writeHead(404);s.end()}).listen(+port,'127.0.0.1');
T
cat > $B/sum.py <<'T'
import json,os,sys,re,collections
B=sys.argv[1]+'/'; O=B+'run/'; SKIP={'html','metrics','memory','artifactReads'}
def sty(v): return {z.split(':',1)[0].strip():z.split(':',1)[1].strip() for z in str(v).split(';') if ':' in z}
def d(p,x,y,o):
    if x==y: return
    if isinstance(x,dict) and isinstance(y,dict):
        for k in sorted({*x,*y}):
            if p or k not in SKIP: d(p+'/'+k,x.get(k),y.get(k),o)
    elif isinstance(x,list) and isinstance(y,list):
        for i in range(max(len(x),len(y))): d(f'{p}/{i}',x[i] if i<len(x) else None,y[i] if i<len(y) else None,o)
    else: o.append((p,x,y))
def norm(t): return re.sub(r'/h/(\d{4})\.(?:jsdom|rust)(?:\.old)?',r'/h/\1',re.sub(r'\.(jsdom|rust)(\.old)?\.json','.json',re.sub(r'served/[0-9a-f]{16}-','served/',t)))
C=collections.Counter(); K=collections.defaultdict(list); out=[]; full=open(sys.argv[2]+'/diffs.jsonl','w')
for l in open(B+'routes.tsv'):
    i,a,r,*_=l.rstrip('\n').split('\t'); D=[]; stop=None
    for v in sys.argv[3:5]:
        f=O+f'{i}.{v}.json'
        if not os.path.exists(f):
            t=open(O+f'{i}.{v}.log').read() if os.path.exists(O+f'{i}.{v}.log') else 'pending'; m=re.search(r'^.*Error.*$',t,re.M); stop=stop or v+' '+(m[0] if m else t[-120:]).strip()[:200]; continue
        x=json.loads(norm(open(f).read())); D.append(x)
        for e in(x.get('failure'),x.get('moduleError')):
            if e: stop=stop or v+' '+(str(e.get('reason') or e.get('message') or e) if isinstance(e,dict) else str(e))[:200]
    if stop: C['stop']+=1; out.append((a,r,'stop',stop,'')); continue
    nodes=json.dumps(D[0].get('tree')).count('"children"')
    o=[]; d('',D[0],D[1],o)
    if not o and json.dumps(D[0].get('tree'))!=json.dumps(D[1].get('tree')): C['other order']+=1; out.append((a,r,'other order','',nodes)); print('ORDER',a,r); continue
    if not o: C['equal']+=1; out.append((a,r,'equal','',nodes)); continue
    C['different']+=1; s=set()
    for p,x,y in o:
        q=re.sub(r'/\d+','/#',re.sub(r'(/children/\d+)+','/..',p))
        if p.endswith('/style'):
            A,Z=sty(x),sty(y)
            for k in {*A,*Z}:
                if A.get(k)!=Z.get(k): s.add('style.'+k); K['style.'+k].append((a,r,str(A.get(k))[:70],str(Z.get(k))[:70]))
        else: s.add(q); K[q].append((a,r,str(x)[:70],str(y)[:70]))
    for p,x,y in o[:300]: full.write(json.dumps((a,r,p,str(x)[:400],str(y)[:400]))+'\n')
    out.append((a,r,'diff',' '.join(sorted(s)),nodes))
print(dict(C)); json.dump(out,open(sys.argv[2]+'/out.json','w'))
for o in out:
    if o[2]=='stop': print('STOP',*o)
for k,v in sorted(K.items(),key=lambda t:-len({x[:2] for x in t[1]})): print(len({x[:2] for x in v}),k,v[0])
T
set +e
has(){ case " $APPS " in *" $1 "*) true;; *) false;; esac; }
get(){ [ -d $W/$1/.git ] || git init -q $W/$1; cd $W/$1; git fetch -q --depth=1 $2 $3 && git checkout -q -f FETCH_HEAD; }
pn(){ npx -y pnpm@$1 "${@:2}"; }; export -f pn
app(){ (set -e; get $1 $2 $3; cd ${6:-.}; bash -ec "$4"; export PATH=$PWD/node_modules/.bin:$PATH; bash -ec "$5"); }
P10="pn 10.33.2 install --frozen-lockfile"
static(){ [ -d "$2" ] && mkdir -p $B/dist/$1 && cp -a "$2/." $B/dist/$1/; }
next(){ mkdir -p $B/dist/$1/_next; cp -a $W/$1/.next/static $B/dist/$1/_next/; cp -a $W/$1/public/. $B/dist/$1/; cd $W/$1/.next/server/app && find . -name "*.html" -exec cp --parents -t $B/dist/$1 {} +; }
show(){ cd $R; set -- $1 $(node -p "const p=require('./scripts/showcase-projects.json').projects.find(p=>p.key==='$1');[p.subdir,p.staticSubdir].join(' ')")
  timeout 1500 target/debug/examples/showcase prepare --root $W --build $1; echo "pin $(git -C $W/$1 rev-parse HEAD)"; static $1 $W/$1/$2/$3; }
one(){ case $1 in
large-router) mkdir -p $W/$1; cd $R; git fetch -q --depth=1 https://github.com/de-novo/dui.git 65c296fca7e6a24a6f6b7e808dfb46299a43bc7f; git archive FETCH_HEAD fixtures/large-router | tar x -C $W/$1 --strip-components=2; cd $W/$1; npm ci; node_modules/.bin/vite build; static $1 $W/$1/dist;;
shadcn-admin) app $1 https://github.com/satnaing/shadcn-admin.git e16c87f213a5ba5e45964e9b67c792105ec74d26 "$P10" "vite build"; static $1 $W/$1/dist;;
shadcn-vue-admin) app $1 https://github.com/Whbbit1999/shadcn-vue-admin.git 8979c8e0b454b72071dde2d5d304e917ac142234 "pn 11.28.11 install --frozen-lockfile" "vite build"; static $1 $W/$1/dist;;
astrowind) app $1 https://github.com/onwidget/astrowind.git 14e1a691f80548dcc36370847b1a02c0d0b12821 "npm ci" "astro build"; static $1 $W/$1/dist;;
astro-paper) app $1 https://github.com/satnaing/astro-paper.git 217c4e3362aa481951a6e1cc8ebde4a468f1074c "$P10" "astro build && pagefind --site dist"; static $1 $W/$1/dist;;
next-shadcn-admin) app $1 https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637 "npm ci" "next build"; next $1;;
shadcn-store) app $1 https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc "$P10" "next build"; next $1;;
memos) app $1 https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61 "pn 11.0.1 install --frozen-lockfile" "vite build" web; static $1 $W/$1/web/dist;;
frigate) app $1 https://github.com/blakeblackshear/frigate.git 9e4d0a6ba192bceeb86e49c33c7bd16833b1eb0b "npm ci" "vite build --base=/" web; static $1 $W/$1/web/dist;;
angular-realworld) app $1 https://github.com/realworld-apps/angular-realworld-example-app.git a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c "git submodule update --init --depth 1; npx -y bun@1.3.5 install --frozen-lockfile --ignore-scripts" "ng build"; static $1 $W/$1/dist/angular-conduit/browser;;
angular-coreui) (export npm_config_ignore_scripts=true; show $1);;
solid-codeimage) (npm install --prefix $W/pn12 pnpm@12.18.0; export PATH=$W/pn12/node_modules/.bin:$PATH; show $1);;
sveltekit-admin) show $1; cd $W/$1; node node_modules/vite/bin/vite.js preview --host 127.0.0.1 --port 5939 --strictPort & V=$!
  curl -s -o /dev/null --retry 30 --retry-connrefused --retry-delay 1 http://127.0.0.1:5939/
  awk -F'\t' '$2=="sveltekit-admin"{print $3"\t"$5}' $B/routes.tsv | while IFS=$'\t' read -r p f; do mkdir -p "$(dirname "$B/dist/$1/client/$f")"; curl -s -o "$B/dist/$1/client/$f" -w "$p %{http_code}\n" "http://127.0.0.1:5939$p"; done; kill $V;;
excalidraw) (unset npm_config_manage_package_manager_versions PNPM_CONFIG_MANAGE_PACKAGE_MANAGER_VERSIONS; show $1);;
*) show $1;; esac; }
cd $R; for v in jsdom rust; do DUI_RUST_DOM=$([ $v = rust ] && echo 1 || echo 0) cargo build --locked -p dui-render-browserless; cp "$(ls -t target/debug/build/dui-render-browserless/*/out/browserless-worker.js | head -1)" $O/w/$v.mjs; sleep 1; done > $OUT/logs/cargo.log 2>&1; tail -2 $OUT/logs/cargo.log
cmp -s $O/w/jsdom.mjs $O/w/rust.mjs && { echo "both workers are the same"; exit 1; }
case "$APPS" in *takeka*|*preact*|*sveltekit*|*react-admin-demo*) npm install --prefix $W/tools pnpm@10.33.2 > $OUT/logs/pnpm.log 2>&1; export PATH=$W/tools/node_modules/.bin:$PATH; cargo build --locked -p dui-check --example showcase > $OUT/logs/show.log 2>&1; tail -1 $OUT/logs/show.log;; esac
for a in $APPS; do (one $a) > $OUT/logs/$a.log 2>&1; echo "$a built, $(find $B/dist/$a -name '*.html' 2>/dev/null | wc -l) pages $(date +%T)"; done
tail -5 $OUT/logs/angular-realworld.log 2>/dev/null
cat > $B/on.py <<'T'
import json,sys
d,app=sys.argv[1:]
P={"username":"mina","bio":"Writes about plants","image":"","following":False}
A=lambda i,s,t:{"slug":s,"title":t,"description":"A short note","body":"## "+t+"\n\nText of the note.","tagList":["plants","home"],"createdAt":"2024-12-30T10:00:00.000Z","updatedAt":"2024-12-30T10:00:00.000Z","favorited":i==0,"favoritesCount":3+i,"author":P}
L=[A(0,"first-steps","First steps on the balcony"),A(1,"watering","Watering in winter")]
R={"/user":{"user":{"email":"mina@example.test","token":"t","username":"mina","bio":P["bio"],"image":""}},"/tags":{"tags":["plants","home","winter"]},"/articles":{"articles":L,"articlesCount":2},"/articles/feed":{"articles":L,"articlesCount":2},"/articles/first-steps":{"article":L[0]},"/articles/first-steps/comments":{"comments":[{"id":1,"body":"Thank you","createdAt":"2024-12-30T11:00:00.000Z","author":P}]},"/profiles/mina":{"profile":P}}
if app=='react-admin-demo': js='localStorage.setItem("username","demo");localStorage.setItem("login","demo");'
else: js=r'''localStorage.setItem("jwtToken","t");const R=@R@;const of=u=>{const p=new URL(u,location.href).pathname.replace(/^\/api/,"");return JSON.stringify(R[p]??{errors:{}})};
window.fetch=async i=>new Response(of(String(i&&i.url||i)),{status:200,headers:{"content-type":"application/json"}});
window.XMLHttpRequest=class extends EventTarget{open(m,u){this.u=u;this.readyState=1}setRequestHeader(){}abort(){}getAllResponseHeaders(){return "content-type: application/json\r\n"}getResponseHeader(){return "application/json"}send(){setTimeout(()=>{this.readyState=4;this.status=200;this.statusText="OK";this.responseURL=new URL(this.u,location.href).href;this.response=this.responseText=of(this.u);const e=new Event("load");this.dispatchEvent(e);this.onload&&this.onload(e);this.dispatchEvent(new Event("loadend"))})}};'''.replace('@R@',json.dumps(R))
s=open(d+'/index.html').read(); i=s.lower().index('<head'); i=s.index('>',i)+1; open(d+'/on.html','w').write(s[:i]+'<script>{'+js+'}</script>'+s[i:])
T
cat > $B/say.py <<'T'
import json,re,sys,glob
for f in sorted(glob.glob(sys.argv[1]+'/n*.log')):
    j=f[:-4]+'.json'; l=open(f).read()
    try: m=json.load(open(j)); h=m['html']; t=re.sub(r'\s+',' ',re.sub(r'<[^>]+>',' ',re.sub(r'<(script|style).*?</\1>','',h,flags=re.S)))[:220]
    except Exception: t='NO REPORT '+str(re.findall(r'the Rust DOM has no [^"\n]*',l)[:1])
    print(f.rsplit('/',1)[1],l.strip().split('\n')[-1],t)
T
python3 -I $B/on.py $B/dist/react-admin-demo react-admin-demo
python3 -I - $B/dist/react-admin-demo/on.html <<'T'
# A log of every focus change, with where the script was, for all three engines.
import sys
js="""<script>{const L=[],n=e=>e&&e.nodeName?e.nodeName+'#'+(e.id||'')+(e.isConnected?'':' gone'):String(e);const put=()=>document.documentElement.setAttribute('data-hook',JSON.stringify([L,n(document.activeElement),[...document.querySelectorAll('.Mui-focused')].map(e=>e.className.slice(0,60)),document.hasFocus()]));
for(const k of ['focus','blur','focusin','focusout'])document.addEventListener(k,e=>{L.push([k,n(e.target),n(e.relatedTarget)]);put()},true);
const P=HTMLElement.prototype;for(const k of ['focus','blur']){const o=P[k];P[k]=function(...a){L.push(['call '+k,n(this),(new Error().stack||'').split('\\n').slice(2,5).join(' < ').replace(/https?:[^ ]*\\//g,'').slice(0,200)]);put();return o.apply(this,a)}}
for(const k of ['removeChild','replaceChild'])for(const Q of [Node.prototype]){const o=Q[k];Q[k]=function(...a){const r=a[a.length-1],h=r&&r.contains&&document.activeElement!==document.body&&r.contains(document.activeElement);const x=o.apply(this,a);if(h){L.push([k+' holds the focus',n(r),n(document.activeElement)]);put()}return x}}
new MutationObserver(m=>{for(const x of m){const v=[x.target.disabled,x.target.hidden];L.push([x.attributeName,n(x.target),String(v)])}put()}).observe(document,{subtree:true,attributes:true,attributeFilter:['disabled','hidden','inert']});
setTimeout(put,0)}</script>""".replace('\\\\','\\')
f=sys.argv[1]; s=open(f).read(); i=s.index('<script>'); open(f,'w').write(s[:i]+js+s[i:])
T
echo > $O/w/xhr-sync-worker.js; echo '{"environment":{}}' > $O/w/s.json; port=6100; : > $O/ports; bad=0
while IFS='|' read -r i a p sub f m; do [ -s "$B/dist/$a$sub/$f" ] || { echo "MISSING $i $a $p $f"; bad=1; }; done < <(tr '\t' '|' < $B/routes.tsv)
while read -r a sub; do node $B/srv.mjs "$B/dist/$a$sub" $port > /dev/null 2>&1 & echo "$a $port" >> $O/ports; port=$((port+1)); done < <(awk -F'\t' '$6=="served"{print $2" "$4}' $B/routes.tsv | sort -u)
sleep 2
page(){ IFS='|' read -r id name path sub file mode <<< "$1"; root=$B/dist/$name$sub
 if [ $mode = served ]; then p=$(grep "^$name " $O/ports | awk '{print $2}'); b="http://127.0.0.1:$p$path"; opts="--served --served-address 127.0.0.1"; else b="https://app.test$path"; opts=--document-scripts; fi
 for v in jsdom rust; do r=$root f=$file; if [ $mode = served ]; then r=$O/h/$id.$v; f=index.html; mkdir -p $r; cat "$root/$file" > $r/index.html; fi
  timeout 240 node --experimental-vm-modules --battery-saver-mode --disable-warning=ExperimentalWarning $O/w/$v.mjs --html "$r/$f" --root "$r" --out $O/$id.$v.json --base-url "$b" --width 1440 --height 920 --state-json $O/w/s.json $opts --heap-cap-bytes 1000000000 > $O/$id.$v.log 2>&1; echo "exit $?" >> $O/$id.$v.log; done; }
export -f page; tr '\t' '|' < $B/routes.tsv | tr '\n' '\0' | xargs -0 -P 4 -I{} bash -c 'page "$1"' _ {}
cat > $B/hook.py <<'T'
import json,re,html,sys,glob
for f in sorted(glob.glob(sys.argv[1]+'/n*.json')):
    if f.endswith('s.json'): continue
    m=json.load(open(f)); h=re.findall(r'data-hook="([^"]*)"',m.get('html') or ''); print(f.rsplit('/',1)[1],html.unescape(h[-1])[:6000] if h else 'no hook')
T
python3 -I $B/hook.py $O
node $B/srv.mjs $B/dist/react-admin-demo 6200 & sleep 1
cat > $B/ch.mjs <<'T'
import {spawn} from 'node:child_process';import fs from 'node:fs';import os from 'node:os';
const out=process.argv[2],sleep=ms=>new Promise(r=>setTimeout(r,ms)),dir=fs.mkdtempSync(os.tmpdir()+'/c-');
const b=spawn('google-chrome',['--headless=new','--remote-debugging-port=0',`--user-data-dir=${dir}`,'--no-sandbox','--lang=en-US','about:blank'],{stdio:['ignore','ignore','pipe']});process.on('exit',()=>b.kill());
const ws=await new Promise(ok=>{let t='';b.stderr.on('data',d=>{t+=d;const m=t.match(/ws:\S+/);if(m)ok(m[0])})}),sock=new WebSocket(ws);await new Promise(r=>sock.onopen=r);let id=0;const wait=new Map();
sock.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){wait.get(m.id)?.(m);wait.delete(m.id)}};
const call=(method,params={},sessionId)=>new Promise((ok,no)=>{wait.set(++id,m=>m.error?no(Error(method+m.error.message)):ok(m.result));sock.send(JSON.stringify({id,method,params,sessionId}))});
for(const p of ['','orders','products','customers']){const {targetId}=await call('Target.createTarget',{url:'about:blank'}),{sessionId:s}=await call('Target.attachToTarget',{targetId,flatten:true});await call('Emulation.setDeviceMetricsOverride',{width:1440,height:920,deviceScaleFactor:1,mobile:false},s);await call('Emulation.setFocusEmulationEnabled',{enabled:true},s);await call('Page.enable',{},s);await call('Page.navigate',{url:`http://127.0.0.1:6200/on.html#/${p}`},s);await sleep(6000);
const v=(await call('Runtime.evaluate',{returnByValue:true,expression:`document.documentElement.getAttribute('data-hook')`},s)).result.value;console.log('CHROME',p,(v||'').slice(0,6000));fs.writeFileSync(`${out}/ra-${p||'home'}.png`,Buffer.from((await call('Page.captureScreenshot',{format:'png'},s)).data,'base64'))}
process.exit();
T
google-chrome --version; timeout 100 node $B/ch.mjs $OUT; date +%T; exit $bad
