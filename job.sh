set -eu
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 DUI_SKIP_CANVAS=1 COREPACK_ENABLE_STRICT=0 npm_config_manage_package_manager_versions=false PNPM_CONFIG_MANAGE_PACKAGE_MANAGER_VERSIONS=false
C=$RUNNER_TEMP/replay
mkdir -p "$C";export C
DUI_RUST_DOM=1 cargo build --locked -p dui-render-browserless >"$C/build" 2>&1
cp "$(ls -t target/debug/build/dui-render-browserless/*/out/browserless-worker.js|head -1)" "$C/w-rust.mjs"
cd "$C"
touch xhr-sync-worker.js
echo '{"environment":{}}' >s.json
echo '{}' >package.json
npm install --no-save --ignore-scripts playwright-core@1.56.1 >install.log 2>&1

get(){ git init -q $W/$1 && cd $W/$1 && git fetch -q --depth=1 $2 $3 && git checkout -q -f FETCH_HEAD; }
pn(){ npx -y pnpm@$1 "${@:2}"; }; export -f pn
app(){ (set -e; get $1 $2 $3; cd ${6:-.}; bash -ec "$4"; export PATH=$PWD/node_modules/.bin:$PATH; bash -ec "$5"); }
P10="pn 10.33.2 install --frozen-lockfile"
export W=$C; (app memos https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61 "pn 11.0.1 install --frozen-lockfile" "vite build" web) >app.log 2>&1;cp -r memos/web/dist .
cat >cases.json <<'END'
[["/", ["Open navigation"]], ["/explore", ["Open navigation"]], ["/memos/m1", ["Open navigation"]], ["/attachments", ["Open navigation"]], ["/setting", ["Open navigation"]]]
END
cat >press.js <<'END'
// Presses one thing that a person can press on this page, then at most one thing that appeared.
// @FIRST@: which one; -1 only lists them. @SECOND@: which of the new ones; -1 none.
{let REST={};const WORKERS=[];{const O=window.Worker;if(O)try{window.Worker=new Proxy(O,{construct(t,a,n){const w=Reflect.construct(t,a,n===window.Worker?t:n),r={from:String(a[0]).replace(/^https?:..[^/]*/,'').slice(0,90),sent:0,got:0,end:0,after:[]};WORKERS.push(r);const p=w.postMessage;w.postMessage=(...x)=>{r.sent++;return p.apply(w,x)};const e=w.terminate;w.terminate=()=>{r.end=1;return e.call(w)};w.addEventListener('message',()=>{r.got++;const b=document.body.innerHTML.length;setTimeout(()=>{const d=document.body.innerHTML.length-b;if(d&&r.after.length<5)r.after.push(d)},50)});return w}})}catch{}};const use=()=>JSON.parse(document.documentElement.getAttribute('data-use')||'{}'),who=()=>JSON.parse(document.documentElement.getAttribute('data-who')||'{}');const FIRST=@FIRST@,SECOND=@SECOND@,CHAIN=@CHAIN@,out={listed:[],fresh:[],steps:[],errors:[]};const seen=new WeakSet;
const KINDS='button,a[href],summary,select,input:not([type=hidden]),textarea,label[for],[contenteditable=""],[contenteditable=true],[contenteditable=plaintext-only],.cm-content,.ProseMirror,[role=textbox],[role=button],[role^=menuitem],[role=tab],[role=option],[role=switch],[role=checkbox],[role=radio],[role=combobox],[role=slider],[role=treeitem],[aria-haspopup],[data-slot$=trigger]';
const closed=e=>{for(let n=e;n&&n.nodeType===1;n=n.parentElement)if(n.hidden||n.getAttribute('aria-hidden')==='true'||n.hasAttribute('inert')||n.style&&(n.style.display==='none'||n.style.visibility==='hidden'))return true;return false};
const usable=()=>[...document.querySelectorAll(KINDS)].filter(e=>(!closed(e)||e.type==='file')&&!e.disabled&&e.getAttribute('aria-disabled')!=='true');
const say=e=>{if(e.matches('.cm-content,.ProseMirror'))return 'editor '+e.className.slice(0,40);const t=(e.getAttribute('aria-label')||e.getAttribute('title')||e.getAttribute('placeholder')||e.innerText||e.textContent||e.getAttribute('name')||'').replace(/\s+/g,' ').trim().slice(0,60);return e.tagName.toLowerCase()+(e.type?'['+e.type+']':'')+(e.getAttribute('role')?'('+e.getAttribute('role')+')':'')+' '+(t||(e.getAttribute('href')||e.id||'').slice(0,60))};
const shot=()=>{const fields=[...document.querySelectorAll('input,textarea,select')].map(e=>e.type==='file'?'':e.value+(e.checked?'*':''));return document.body.innerHTML+'\n'+fields.join('|')+'\n'+location.href};
const PNG=()=>Uint8Array.from(atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='),c=>c.charCodeAt(0));
const fire=(e,T,type,more)=>e.dispatchEvent(new T(type,{bubbles:true,cancelable:true,composed:true,view:window,button:0,detail:1,clientX:5,clientY:5,...more}));
const press=e=>{const P=window.PointerEvent||MouseEvent,p={pointerId:1,pointerType:'mouse',isPrimary:true};
 fire(e,P,'pointerover',p);fire(e,P,'pointerenter',{...p,bubbles:false});fire(e,MouseEvent,'mouseover');fire(e,P,'pointermove',p);fire(e,MouseEvent,'mousemove');
 fire(e,P,'pointerdown',{...p,buttons:1});if(fire(e,MouseEvent,'mousedown',{buttons:1})&&e.focus)e.focus();fire(e,P,'pointerup',p);fire(e,MouseEvent,'mouseup');if(e.isConnected)e.click?e.click():fire(e,MouseEvent,'click')};
const act=e=>{if(e.type==='file'){const list=[new File([PNG()],'plant.png',{type:'image/png',lastModified:0})];list.item=i=>list[i]??null;Object.defineProperty(e,'files',{configurable:true,value:list});fire(e,Event,'input');fire(e,Event,'change');return 'file chosen'}
 if(e.tagName==='TEXTAREA'||e.tagName==='INPUT'&&!/^(checkbox|radio|button|submit|reset|range|color|image)$/.test(e.type)){press(e);const v=/number|range/.test(e.type)?'3':e.type==='month'?'2025-02':e.type==='date'?'2025-02-03':'sample';const set=Object.getOwnPropertyDescriptor(Object.getPrototypeOf(e),'value')?.set;set?set.call(e,v):e.value=v;fire(e,InputEvent,'input',{data:v,inputType:'insertText'});fire(e,Event,'change');fire(e,KeyboardEvent,'keydown',{key:'Enter',code:'Enter'});fire(e,KeyboardEvent,'keyup',{key:'Enter',code:'Enter'});return 'text put in'}
 if(e.tagName!=='TEXTAREA'&&e.tagName!=='INPUT'&&(e.isContentEditable||e.matches('[contenteditable],.cm-content,.ProseMirror,[role=textbox]'))){press(e);const put=(inputType,data)=>{fire(e,InputEvent,'beforeinput',{inputType,data});fire(e,InputEvent,'input',{inputType,data})},key=(key,more={})=>{fire(e,KeyboardEvent,'keydown',{key,...more});fire(e,KeyboardEvent,'keyup',{key,...more})};
  put('insertText','first line sample');key('Enter');put('insertParagraph',null);put('insertText','second line');
  if(!/first line/.test(e.textContent)){const line=e.querySelector('.cm-line,p,[data-block] ,div')||e;line.textContent='first line sample';const next=line===e?null:line.cloneNode(false);if(next){next.textContent='second line';line.after(next)}fire(e,InputEvent,'input',{data:'sample',inputType:'insertText'})}
  try{const texts=[],walk=document.createTreeWalker(e,4);while(walk.nextNode())if(walk.currentNode.data.trim())texts.push(walk.currentNode);const S=getSelection(),l=texts[texts.length-1];if(l){S.setBaseAndExtent(texts[0],Math.min(2,texts[0].length),l,Math.min(3,l.length));document.dispatchEvent(new Event('selectionchange'))}}catch(x){out.errors.push('selection '+x)}
  for(const [key,more] of [['ArrowLeft',{}],['ArrowDown',{shiftKey:true}],['b',{ctrlKey:true}]]){fire(e,KeyboardEvent,'keydown',{key,...more});fire(e,KeyboardEvent,'keyup',{key,...more})}return 'text put in, selected and set bold'}
 press(e);return 'pressed'};
addEventListener('error',e=>out.errors.push(String(e.message).slice(0,200)));addEventListener('unhandledrejection',e=>out.errors.push('rejected '+String(e.reason&&e.reason.message||e.reason).slice(0,200)));
const real=CSS.registerProperty.bind(CSS),defs=[];CSS.registerProperty=d=>{const result=real(d);if(d.syntax==='<number>')defs.push(d.name);return result};const axes=()=>{const e=document.createElement('div');document.body.appendChild(e);const values=defs.map(n=>{const read=()=>getComputedStyle(e).getPropertyValue(n);const start=read();e.style.setProperty(n,'.5');return [start,read()]});e.remove();return values};const write=()=>document.documentElement.setAttribute('data-presses',JSON.stringify({...out,rest:REST,workers:WORKERS}));
const step=(e,name)=>{const before=shot(),mark=use(),s={what:say(e),name};try{s.did=act(e)}catch(x){s.threw=String(x).slice(0,200)}out.steps.push(s);write();
 return new Promise(done=>setTimeout(()=>{s.axes=axes();s.changed=shot()!==before;{const now=use(),by=who();s.called={};for(const k in now)if(now[k]>(mark[k]||0))s.called[k]=[now[k]-(mark[k]||0),by[k]]}s.url=location.pathname+location.search+location.hash;write();done()},1500))};
const go=async()=>{REST=use();if(CHAIN){await chain();return}const all=usable();all.forEach(e=>seen.add(e));out.listed=all.map(say);write();if(FIRST<0||!all[FIRST])return;await step(all[FIRST],FIRST);
 const fresh=usable().filter(e=>!seen.has(e));out.fresh=fresh.map(say);write();if(SECOND>=0&&fresh[SECOND])await step(fresh[SECOND],SECOND)};
const chain=async()=>{let old=new Set;for(const want of CHAIN){const all=usable(),re=new RegExp(want,'i'),hits=all.filter(e=>re.test(say(e)));const e=hits.find(e=>!old.has(e))||hits[0];if(!e){out.steps.push({what:want,missing:true});out.fresh=all.filter(e=>!old.has(e)).map(say).slice(0,40);write();return}old=new Set(all);await step(e,want);await new Promise(d=>setTimeout(d,2000))}write()};
const start=()=>setTimeout(go,@WAIT@);document.readyState==='loading'?addEventListener('DOMContentLoaded',start):start()}

END
cat >data-memos.js <<'END'
{const R={"AuthService/RefreshToken": "CgthYWEuYmJiLmNjYxIGCICu17sG", "AuthService/GetCurrentUser": "CiwKCnVzZXJzL21pbmESBG1pbmEaBE1pbmFAAkgBUgYIgL33twZaBgiAvfe3Bg==", "InstanceService/GetInstanceProfile": "CgYwLjMwLjAiADosCgp1c2Vycy9taW5hEgRtaW5hGgRNaW5hQAJIAVIGCIC997cGWgYIgL33twY=", "InstanceService/BatchGetInstanceSettings": "Ch0KGWluc3RhbmNlL3NldHRpbmdzL0dFTkVSQUwSAA==", "InstanceService/GetInstanceSetting": "ChlpbnN0YW5jZS9zZXR0aW5ncy9HRU5FUkFMEgA=", "MemoService/ListMemos": "Cs4CCghtZW1vcy9tMRIKdXNlcnMvbWluYSKNAVdhdGNoIHRoaXM6Cgo8aWZyYW1lIHdpZHRoPSI1NjAiIGhlaWdodD0iMzE1IiBzcmM9Imh0dHBzOi8vd3d3LnlvdXR1YmUuY29tL2VtYmVkL2d4QmtnaGxnbFRnIiB0aXRsZT0iVmlkZW8iIGFsbG93ZnVsbHNjcmVlbj48L2lmcmFtZT4KCkxhdGVyLjADOAFyAHqNAVdhdGNoIHRoaXM6Cgo8aWZyYW1lIHdpZHRoPSI1NjAiIGhlaWdodD0iMzE1IiBzcmM9Imh0dHBzOi8vd3d3LnlvdXR1YmUuY29tL2VtYmVkL2d4QmtnaGxnbFRnIiB0aXRsZT0iVmlkZW8iIGFsbG93ZnVsbHNjcmVlbj48L2lmcmFtZT4KCkxhdGVyLoIBBgjg0tG7BooBBgjg0tG7BgpoCghtZW1vcy9tMhIKdXNlcnMvbWluYSIbQm9vayB0aGUgdHJhaW4gdG8gKipCdXNhbioqMAM4AXIAehtCb29rIHRoZSB0cmFpbiB0byAqKkJ1c2FuKiqCAQYIgKLCuwaKAQYIgKLCuwY=", "UserService/BatchGetUsers": "CiwKCnVzZXJzL21pbmESBG1pbmEaBE1pbmFAAkgBUgYIgL33twZaBgiAvfe3Bg==", "UserService/GetUser": "Cgp1c2Vycy9taW5hEgRtaW5hGgRNaW5hQAJIAVIGCIC997cGWgYIgL33twY="};window.__asked=[];window.fetch=async(i,o)=>{const u=String(i&&i.url||i),k=u.split("memos.api.")[1]||u;__asked.push(k);
if(k in R)return new Response(Uint8Array.from(atob(R[k]),c=>c.charCodeAt(0)),{status:200,headers:{"content-type":"application/proto"}});
return new Response(new Uint8Array(0),{status:200,headers:{"content-type":"application/proto"}})};
document.addEventListener("DOMContentLoaded",()=>setTimeout(()=>document.documentElement.setAttribute("data-asked",__asked.join(" ")),3000))}
END
cat >counter.py <<'END'
COUNT=''
END
cat >cli.py <<'END'
# clicks.py PAGES.tsv OUT: at most 30 presses a page, each in a fresh run, on the document of jsdom and on the one in Rust.
# PAGES.tsv: app, folder of the build, file, path. Needs w-jsdom.mjs, w-rust.mjs, press.js, counter.py and data-APP.js beside it.
import sys,os,subprocess,json,re,html,time,concurrent.futures as cf
here=os.path.dirname(os.path.abspath(__file__)); exec(open(here+'/counter.py').read()); PRESS=open(here+'/press.js').read(); OUT=sys.argv[2]; os.makedirs(here+'/o',exist_ok=True); os.makedirs(OUT,exist_ok=True)
MOST=int(os.environ.get('MOST','30')); DOMS=os.environ.get('DOMS','jsdom rust').split()
STRONG=re.compile(r'file|upload|import|export|download|copy|save|add|create|new|edit|share|search|attach|image|picture|play|map|crop|print|markup|filter|column|date|month|calendar|more|menu|view|select|bold|format|preview',re.I)
def run(app,folder,file,path,first,second,dom,name,chain=None):
    s=open(f'{folder}/{file}',errors='surrogateescape').read(); m=re.search(r'<head(?:\s[^>]*)?>',s,re.I) or re.search(r'<html(?:\s[^>]*)?>',s,re.I)
    f=f'{here}/data-{app}.js'; data=open(f).read() if os.path.exists(f) else ''
    js=PRESS.replace('@FIRST@',str(first)).replace('@SECOND@',str(second)).replace('@WAIT@','4000').replace('@CHAIN@',json.dumps(chain)); page=os.path.join(folder,os.path.dirname(file),f'press-{name}-{dom}.html')
    open(page,'w',errors='surrogateescape').write(s[:m.end()]+COUNT+'<script>'+data+js+'</script>'+s[m.end():])
    out=f'{here}/o/{name}-{dom}.json'; t=time.time()
    r=subprocess.run(['timeout','60','node','--experimental-vm-modules','--disable-warning=ExperimentalWarning',f'{here}/w-{dom}.mjs','--html',page,'--root',folder,'--out',out,'--base-url','https://app.test'+path,'--width','1440','--height','920','--state-json',here+'/s.json','--shell-classic-scripts' if app in('next-shadcn-admin','shadcn-store') else '--document-scripts','--heap-cap-bytes','1500000000'],capture_output=True,text=True)
    os.remove(page); res={'exit':r.returncode,'seconds':round(time.time()-t,1)}
    if os.path.exists(out):
        d=json.load(open(out)); os.remove(out); h=d['html']; m=re.search(r'data-presses="([^"]*)"',h)
        if m: res.update(json.loads(html.unescape(m[1])))
        body=re.sub(r'press-[\w.-]*\.html|/[^" ]*/press-','PAGE',re.sub(r' data-(?:presses|use|who|asked)="[^"]*"','',h)); body=re.sub(r'<script>.*?</script>','',body,count=2,flags=re.S)
        res['html']=body; res['missing']=d['missingBrowserApis']
        for k in('failure','moduleError'):
            if d.get(k): res[k]=json.dumps(d[k])[:300]
        if d.get('uncaughtErrors'): res['uncaught']=[str(e.get('message',e) if isinstance(e,dict) else e)[:200] for e in d['uncaughtErrors'][:3]]
        w=d.get('network',{}); res['pending']=len(w.get('pending',[])) if isinstance(w.get('pending'),list) else w.get('pending')
        res['blobImages']=len(re.findall(r'<(?:img|video|source)[^>]*src="blob:',h)); res['frames']=len(re.findall(r'<iframe',h))
    if r.returncode: m=re.search(r"the Rust DOM has no [^\n\"]*|[A-Z]\w*Error: [^\n]*",r.stderr); res['stop']=(m[0] if m else r.stderr[-200:] or 'over the time')[:220]
    return res
app='memos'

for i,(path,chain) in enumerate(json.load(open('cases.json'))):
 r=run(app,here+'/dist','index.html',path,-1,-1,'rust',str(i),chain)
 steps=r.get('steps',[])
 ok=not any(r.get(k) for k in ('exit','stop','failure','moduleError','uncaught')) and len(steps)==len(chain) and all(s.get('did')=='pressed' and 'axes' in s for s in steps)
 print(i,path,ok,[s.get('axes') for s in steps],r['exit'],len(steps),[s.get('changed') for s in steps],flush=True)

END
cat >chrome.cjs <<'END'

const fs=require('fs'),{chromium}=require('playwright-core'),cases=require('./cases.json');
(async()=>{const b=await chromium.launch({executablePath:process.env.CHROME,args:['--no-sandbox']});
const data=fs.readFileSync(fs.readdirSync('.').find(x=>x.startsWith('data-')),'utf8');
for(const [i,[path,chain]] of cases.entries()){
const p=await b.newPage({viewport:{width:1440,height:920}});
try{
const press=fs.readFileSync('press.js','utf8').replaceAll('@CHAIN@',JSON.stringify(chain)).replaceAll('@FIRST@','-1').replaceAll('@SECOND@','-1').replaceAll('@WAIT@','4000');
await p.route('**/*',route=>{const u=new URL(route.request().url());if(u.origin!='http://127.0.0.1:8124')return route.abort();if(route.request().isNavigationRequest())return route.fulfill({contentType:'text/html',body:fs.readFileSync('dist/index.html','utf8').replace('<head>',()=>'<head><script>'+data+press+'</script>')});return route.continue()});
await p.goto('http://127.0.0.1:8124'+path,{waitUntil:'domcontentloaded'});
await p.waitForTimeout(4300+3500*chain.length);
const steps=await p.evaluate(()=>JSON.parse(document.documentElement.getAttribute('data-presses')||'{}').steps||[]);
console.log(i,path,steps.length===chain.length&&steps.every(s=>s.did==='pressed'&&s.axes),JSON.stringify(steps.map(s=>s.axes)),JSON.stringify(steps.map(s=>s.changed)));
}catch(e){console.log(i,path,'failed')}finally{await p.close()}
}await b.close()})().catch(()=>process.exit(1));

END
python3 -m http.server --bind 127.0.0.1 --directory dist 8124 >server.log 2>&1 &
server=$!
trap 'kill "$server" || true' EXIT
export CHROME=$(which google-chrome)
"$CHROME" --version
node chrome.cjs >chrome.log 2>chrome.err &
chrome=$!
python3 cli.py unused tmp >rust.log 2>rust.err
wait "$chrome"
cat chrome.log rust.log

