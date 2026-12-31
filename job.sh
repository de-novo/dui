# Tests before and after a change of the renderer, and a covered card of a public app with made-up answers beside Chrome.
export npm_config_fund=false npm_config_audit=false COREPACK_ENABLE_STRICT=0 DUI_SKIP_CANVAS=1 npm_config_manage_package_manager_versions=false PNPM_CONFIG_MANAGE_PACKAGE_MANAGER_VERSIONS=false CARGO_PROFILE_DEV_DEBUG=0
R=$PWD; W=$HOME/app; mkdir -p $W $OUT/logs $OUT/pic $OUT/m; echo "head $(git rev-parse HEAD)"
(sudo apt-get update && sudo apt-get install -y --no-install-recommends build-essential fonts-dejavu-core pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers) > $OUT/logs/apt.log 2>&1
(cd $W; git init -q .; git fetch -q --depth=1 https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61; git checkout -q -f FETCH_HEAD); A=$W/web
(cd $A; npx -y pnpm@11.0.1 install --frozen-lockfile; node_modules/.bin/vite build) > $OUT/logs/app.log 2>&1; tail -2 $OUT/logs/app.log; date +%T
git fetch -q --unshallow origin 2>/dev/null || true; T=1be7fd1eb; N=098fa496c; B=06d4fdd16; H=$(git rev-parse HEAD); git worktree add -q $HOME/base $B; git worktree add -q $HOME/red $N; bad=0; mkdir -p $OUT/bin
for v in red head; do R1=$R; [ $v = red ] && R1=$HOME/red; (cd $R1/apps/desktop; cargo test --locked --lib --bins --target-dir $HOME/tk $([ $v = red ] && echo a_card_says_that_a_blur) > $OUT/logs/desk-$v.log 2>&1 && echo "desktop $v: passed" || echo "desktop $v: failed"; grep -E "FAILED|a_card_says_that|panicked|test result|^error" $OUT/logs/desk-$v.log | head -30 || true); done; rm -rf $HOME/tk; date +%T
(cd adapters/render-gpui; cargo test --locked --target-dir $HOME/tg > $OUT/logs/green.log 2>&1 && echo "green: passed" || echo "green: failed"; grep -E "FAILED|panicked|test result|^error" $OUT/logs/green.log | head -30 || true); date +%T
for v in base head; do R1=$R; [ $v = base ] && R1=$HOME/base; (cd $R1/adapters/render-gpui/tools/draw-models; cargo build --locked --target-dir $HOME/td-$v > $OUT/logs/draw-$v.log 2>&1 || tail -5 $OUT/logs/draw-$v.log); cp $HOME/td-$v/debug/draw-models $OUT/bin/draw-$v; rm -rf $HOME/td-$v; strip $OUT/bin/draw-$v; done; cmp $OUT/bin/draw-base $OUT/bin/draw-head && bad=1; date +%T
cargo build --locked -p dui > $OUT/logs/dui.log 2>&1; cp target/debug/dui $HOME/dui0; date +%T
cat > $HOME/mk.py <<'T'
# mk.py DIST OUT: the build of memos with canned answers, one page for each state
import base64,json,sys,os,shutil
import base64,json
def v(n):
    o=b''
    while True:
        b=n&127; n>>=7
        if n: o+=bytes([b|128])
        else: return o+bytes([b])
def F(*fs):
    o=b''
    for n,x in fs:
        if isinstance(x,bool): x=int(x)
        if isinstance(x,int): o+=v(n<<3)+v(x)
        else:
            if isinstance(x,str): x=x.encode()
            o+=v(n<<3|2)+v(len(x))+x
    return o
T=lambda s:F((1,s)); now=1735689600
user=F((1,'users/mina'),(2,'mina'),(3,'Mina'),(8,2),(9,1),(10,T(now-86400*90)),(11,T(now-86400*90)))
memo=lambda i,c,age,vis=3:F((1,f'memos/m{i}'),(2,'users/mina'),(4,c),(6,vis),(7,1),(14,b''),(15,c),(16,T(now-age)),(17,T(now-age)))
gen=F((1,'instance/settings/GENERAL'),(2,b''))
R={'AuthService/RefreshToken':F((1,'aaa.bbb.ccc'),(2,T(now+86400))),'AuthService/GetCurrentUser':F((1,user)),'InstanceService/GetInstanceProfile':F((1,'0.30.0'),(4,''),(7,user)),
'InstanceService/BatchGetInstanceSettings':F((1,gen)),
'InstanceService/GetInstanceSetting':gen,
'MemoService/ListMemos':F((1,memo(1,'Water the plants on the balcony',7200)),(1,memo(2,'Book the train to **Busan**',86400*3))),
'UserService/BatchGetUsers':F((1,user)),'UserService/GetUser':user}
def memo2(i,c,age,tags): return F((1,f'memos/m{i}'),(2,'users/mina'),(4,c),(6,3),(7,1),*[(13,t) for t in tags],(14,b''),(15,c),(16,T(now-age)),(17,T(now-age)))
R['MemoService/ListMemos']=F((1,memo2(1,'Water the plants on the balcony',7200,[])),(1,memo2(2,'Gift for Yuna is a red bicycle, hidden behind the shelf in the cellar.\n\nPick up the bell on Friday #secret',86400*3,['secret'])))
R['UserService/ListUserSettings']=F((1,F((1,'users/mina/settings/TAGS'),(4,F((1,F((1,'secret'),(2,F((2,True))))))))))
click='''const S=ms=>new Promise(r=>setTimeout(r,ms)),find=async f=>{for(let i=0;i<60;i++){const e=f();if(e)return e;await S(50)}throw Error("not found: "+f)};
const hit=e=>{for(const [t,C] of [["pointerdown",PointerEvent],["mousedown",MouseEvent],["pointerup",PointerEvent],["mouseup",MouseEvent],["click",MouseEvent]])e.dispatchEvent(new C(t,{bubbles:true,cancelable:true,button:0,detail:1,pointerType:"mouse"}))};
const log=[];const P=Range.prototype,o=P.selectNodeContents;P.selectNodeContents=function(n){log.push(n.nodeName+":"+n.textContent.slice(0,40));return o.call(this,n)};
'''
ACT={'plain':'','env':'log.push(String(isSecureContext),typeof navigator.clipboard,typeof document.execCommand,location.origin);','copy':'''hit(await find(()=>document.querySelector('[aria-haspopup="menu"][aria-label="More"]')));log.push("menu");
const item=r=>find(()=>[...document.querySelectorAll('[role=menuitem]')].find(e=>r.test(e.textContent)));const sub=await item(/^Copy$/);sub.focus();await S(100);sub.dispatchEvent(new KeyboardEvent("keydown",{key:"ArrowRight",code:"ArrowRight",bubbles:true,cancelable:true}));log.push("submenu");hit(await item(/^Copy link/i));log.push("clicked");await find(()=>/copied/i.test(document.body.innerText||document.body.textContent));log.push("toast");''',
'home':'''const at=()=>{const s=getSelection(),n=s.anchorNode;return [n&&n.nodeName,n&&n.textContent.slice(0,20),s.anchorOffset,s.focusOffset,s.anchorNode===s.focusNode,s.rangeCount,s.isCollapsed]};document.addEventListener("selectionchange",()=>{window.__sc=1+(window.__sc||0)});
await find(()=>document.activeElement&&document.activeElement.closest("[contenteditable]"));await find(()=>getSelection().rangeCount);await S(300);log.push(at());log.push("selectionchange "+(window.__sc>0));''',
'key':'''const at=()=>{const s=getSelection(),n=s.anchorNode;return [n&&n.nodeName,n&&n.textContent.slice(0,20),s.anchorOffset,s.focusOffset,s.rangeCount]};
hit(await find(()=>document.querySelector('[aria-haspopup="menu"][aria-label="More"]')));hit(await find(()=>[...document.querySelectorAll('[role=menuitem]')].find(e=>/^Edit$/.test(e.textContent))));
await find(()=>document.activeElement&&document.activeElement.closest("[contenteditable]"));await find(()=>getSelection().rangeCount);await S(300);log.push(at());
for(const k of ["ArrowUp","ArrowLeft","Home","ArrowDown"]){document.activeElement.dispatchEvent(new KeyboardEvent("keydown",{key:k,code:k,bubbles:true,cancelable:true}));await S(60);log.push([k,...at()])}''',
'cover':'''await find(()=>document.querySelector("canvas"));await S(300);const c=document.querySelector("canvas"),b=c.getBoundingClientRect();log.push("canvas "+[c.width,c.height,"ready" in c.dataset,b.width,b.height]);'''}
def page(act): return '''<script>{const R=%s;const D0=Date;if(D0.now()>1.75e12){const off=D0.now()-1735689600000;globalThis.Date=class extends D0{constructor(...a){a.length?super(...a):super(D0.now()-off)}static now(){return D0.now()-off}}}window.fetch=async(i,o)=>{const u=String(i&&i.url||i),k=u.split("memos.api.")[1]||u;
if(k in R)return new Response(Uint8Array.from(atob(R[k]),c=>c.charCodeAt(0)),{status:200,headers:{"content-type":"application/proto"}});
return new Response(new Uint8Array(0),{status:200,headers:{"content-type":"application/proto"}})};
document.addEventListener("DOMContentLoaded",async()=>{%s try{%s}catch(e){log.push("ERR "+e.message)}for(const e of [document.documentElement,document.body])e.setAttribute("data-hook",JSON.stringify(log))})}</script>'''%(json.dumps({k:base64.b64encode(b).decode() for k,b in R.items()}),click,act)
dist,out=sys.argv[1:]
if not os.path.exists(out): shutil.copytree(dist,out)
s=open(dist+'/index.html').read(); i=s.index('<head>')+6
for n,a in ACT.items(): open(f'{out}/{n}.html','w').write(s[:i]+page(a)+s[i:])
T
cat > $HOME/addr.py <<'T'
# Give each page its route before the app starts and its own address back when the app has drawn it.
import sys
for n in ('copy','cover','home','key'):
    f=f'{sys.argv[1]}/{n}.html'; s=open(f).read(); at='/' if n=='home' else '/explore'
    if 'const own=' in s: continue
    i=s.index('<head>')+6
    s=s[:i]+'<script>if(location.pathname=="/%s.html"){const own=location.href;history.replaceState(null,"","%s");const back=()=>document.querySelector("#root main,#root [contenteditable],#root article")?history.replaceState(history.state,"",own):setTimeout(back,20);addEventListener("DOMContentLoaded",back)}</script>'%(n,at)+s[i:]
    open(f,'w').write(s)
T
python3 -I $HOME/mk.py $A/dist $HOME/d; python3 -I $HOME/addr.py $HOME/d; ls $HOME/d | head -20
cat > $HOME/srv.py <<'T'
import http.server,os,sys
root,state,port=sys.argv[1:]
class H(http.server.SimpleHTTPRequestHandler):
    def __init__(s,*a): super().__init__(*a,directory=root)
    def do_GET(s):
        if not os.path.isfile(root+s.path.split('?')[0]): s.path='/'+state+'.html'
        super().do_GET()
    def log_message(s,*a): pass
http.server.ThreadingHTTPServer(('127.0.0.1',int(port)),H).serve_forever()
T
python3 $HOME/srv.py $HOME/d cover 5992 & SRV=$!; trap 'kill $SRV 2>/dev/null' EXIT; sleep 1
cat > $HOME/shot.mjs <<'T'
import {spawn} from 'node:child_process';import fs from 'node:fs';import os from 'node:os';
const out=process.argv[2],sleep=ms=>new Promise(r=>setTimeout(r,ms)),dir=fs.mkdtempSync(os.tmpdir()+'/c-');
const b=spawn('google-chrome',['--headless=new','--remote-debugging-port=0',`--user-data-dir=${dir}`,'--no-sandbox','--lang=en-US','--host-resolver-rules=MAP app.test 127.0.0.1','about:blank'],{stdio:['ignore','ignore','pipe'],env:{...process.env,TZ:'Asia/Seoul'}});process.on('exit',()=>b.kill());
const ws=await new Promise(ok=>{let t='';b.stderr.on('data',d=>{t+=d;const m=t.match(/ws:\S+/);if(m)ok(m[0])})}),sock=new WebSocket(ws);await new Promise(r=>sock.onopen=r);let id=0;const wait=new Map();
sock.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){wait.get(m.id)?.(m);wait.delete(m.id)}};
const call=(method,params={},sessionId)=>new Promise((ok,no)=>{wait.set(++id,m=>m.error?no(Error(method+m.error.message)):ok(m.result));sock.send(JSON.stringify({id,method,params,sessionId}))});
for(const [w,h] of [[1440,920],[390,844]])for(const [p,port,at] of [['cover',5992,'/explore']]){const {targetId}=await call('Target.createTarget',{url:'about:blank'}),{sessionId:s}=await call('Target.attachToTarget',{targetId,flatten:true});await call('Emulation.setDeviceMetricsOverride',{width:w,height:h,deviceScaleFactor:1,mobile:false},s);await call('Page.enable',{},s);await call('Page.navigate',{url:`http://app.test:${port}${at}`},s);
let v;for(let i=0;i<100;i++){await sleep(100);v=(await call('Runtime.evaluate',{returnByValue:true,expression:`document.documentElement.getAttribute('data-hook')`},s)).result.value;if(v)break}await sleep(400);
fs.writeFileSync(`${out}/${p}-${w}-chrome.png`,Buffer.from((await call('Page.captureScreenshot',{format:'png'},s)).data,'base64'));console.log('CHROME',p,w,v)}
process.exit();
T
google-chrome --version; timeout 120 node $HOME/shot.mjs $OUT/pic
U=$HOME; cd $U/d; export HOME=$HOME/h; mkdir -p $HOME $U/x
timeout 600 $U/dui0 map . --html-dir . --direct-only > $OUT/logs/map.json 2> $OUT/logs/map.err || { tail -5 $OUT/logs/map.err; exit 1; }
run=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $OUT/logs/map.json); case $run in /*) ;; *) run=$U/d/$run;; esac; date +%T; : > $U/list
ex(){ v=$1 p=$2 w=$3 k=$4; h=$([ $w = 390 ] && echo 844 || echo 920); $U/dui$v --offline expand $run/source-model.json --component "$p.html#document" --execute --execute-html $U/d/$p.html --execute-root $U/d --execute-base-url http://app.test/$p.html --width $w --height $h --out $U/x/$k.json --omit-expansion-report --execution-report $U/x/$k-report.json > $OUT/logs/$k.json 2> $OUT/logs/$k.err || { bad=1; tail -3 $OUT/logs/$k.err; }
 python3 -I - $OUT/logs/$k.json $U/x/$k-report.json $k <<'P' || bad=1
import json,sys,re,html
e=json.load(open(sys.argv[1])).get("execution") or {}; print(sys.argv[3],e.get("status"),str(e.get("reason") or "")[:300])
r=json.load(open(sys.argv[2])); m=re.findall(r'data-hook="([^"]*)"',r.get("html") or ""); print("  hook",html.unescape(m[-1])[:900] if m else None)
print("  failure",str(r.get("failure"))[:300],"missing",str(r.get("missingBrowserApis"))[:300]); sys.exit(e.get("status")!="executed")
P
}
for v in base head; do : > $U/list-$v; done; for w in 1440 390; do h=$([ $w = 390 ] && echo 844 || echo 920); k=cover-$w; ex 0 cover $w $k; for v in base head; do printf '%s\t%s\t%s\t%s\n' $U/x/$k.json $OUT/pic/$k-$v.png $w $h >> $U/list-$v; done; done
for v in base head; do $OUT/bin/draw-$v $U/list-$v > $OUT/logs/pic-$v.log 2>&1 || bad=1; echo "== $v"; { grep -h unrenderable $OUT/logs/pic-$v.log || true; } | sort | uniq -c; done; ls -l $OUT/pic; exit $bad
