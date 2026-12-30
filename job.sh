export NEXT_TELEMETRY_DISABLED=1 npm_config_fund=false npm_config_audit=false
R=$PWD; W=$HOME/dev; mkdir -p $W $OUT/logs; echo "head $(git rev-parse HEAD)"
get(){ [ -d $W/$1/.git ] || git init -q $W/$1; cd $W/$1; git fetch -q --depth=1 $2 $3 && git checkout -q -f FETCH_HEAD; }
(get next https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; [ -x node_modules/.bin/next ] || npm ci; rm -rf .next) > $OUT/logs/next-i.log 2>&1 & A=$!
(mkdir -p $HOME/cft; cd $HOME/cft; ls -d chrome-headless-shell/*/*/chrome-headless-shell 2>/dev/null || npx -y @puppeteer/browsers install chrome-headless-shell@stable) > $OUT/logs/chrome.log 2>&1 & C=$!
cd $R; command -v trunk || cargo install trunk --version '=0.22.2' --locked > $OUT/logs/trunk.log 2>&1
cargo build --locked --release -p dui > $OUT/logs/dui.log 2>&1; cargo run --locked -p dui-check -- gpui-web-build --viewer > $OUT/logs/web.log 2>&1
wait $A; wait $C; export CHROME=$(ls -d $HOME/cft/chrome-headless-shell/*/*/chrome-headless-shell | tail -1); $CHROME --version; date +%T
cat > $W/look.mjs <<'J'
// look.mjs OUT VIEWER APP FILE: the card of a screen whose page is opened while its build error is there
import {spawn} from 'node:child_process';import fs from 'node:fs';import os from 'node:os';
const [,,out,viewer,app,file]=process.argv,sleep=ms=>new Promise(r=>setTimeout(r,ms));fs.mkdirSync(out,{recursive:true});
const dir=fs.mkdtempSync(os.tmpdir()+'/look-'),b=spawn(process.env.CHROME,['--headless','--remote-debugging-port=0',`--user-data-dir=${dir}`,'--no-sandbox','--enable-unsafe-swiftshader','--use-angle=swiftshader','--hide-scrollbars','about:blank'],{stdio:['ignore','ignore','pipe']});
const ws=await new Promise(ok=>{let t='';b.stderr.on('data',d=>{t+=d;const m=t.match(/ws:\S+/);if(m)ok(m[0])})}),sock=new WebSocket(ws);await new Promise(r=>sock.onopen=r);let id=0;const wait=new Map();
sock.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){wait.get(m.id)?.(m);wait.delete(m.id)}};process.on('exit',()=>b.kill());
const call=(method,params={},sessionId)=>new Promise((ok,no)=>{wait.set(++id,m=>m.error?no(Error(method+m.error.message)):ok(m.result));sock.send(JSON.stringify({id,method,params,sessionId}))});
const tab=async(url,w,h)=>{const {targetId}=await call('Target.createTarget',{url:'about:blank'}),{sessionId:s}=await call('Target.attachToTarget',{targetId,flatten:true});await call('Page.enable',{},s);await call('Emulation.setDeviceMetricsOverride',{width:w,height:h,deviceScaleFactor:1,mobile:false},s);await call('Page.navigate',{url},s);return s};
const shot=async(s,name)=>fs.writeFileSync(`${out}/${name}.png`,Buffer.from((await call('Page.captureScreenshot',{format:'png'},s)).data,'base64'));
const t0=Date.now(),T=()=>((Date.now()-t0)/1000).toFixed(1),src=fs.readFileSync(file,'utf8'),bad='const broken = (;\n'+src,main='route:/dashboard/default',other='route:/dashboard/analytics';
const page='/dashboard/default',code=async()=>(await fetch(app+page)).status;let n=0,last='',v;
const state=async()=>JSON.parse((await call('Runtime.evaluate',{expression:"document.documentElement?.dataset.duiGpui||'{}'"},v)).result.value??'{}');
const rows=s=>s.live?.screens??s.live??[];
const watch=async(what,secs,over=()=>false)=>{const end=Date.now()+secs*1000;let ok=0;while(Date.now()<end){const s=await state(),r=rows(s).find?.(x=>x.screen===main),k=r&&JSON.stringify({condition:r.condition,reason:r.reason,number:r.number??r.picture?.number,painted:r.painted});if(k&&k!==last){last=k;const f=String(n++).padStart(2,'0')+'-'+what;console.log(T(),what,f,k.slice(0,1500));await sleep(300);await shot(v,f)}if(r&&over(r)){if(++ok>12)break}else ok=0;await sleep(250)}console.log(T(),what,'over',last.slice(0,300));await shot(v,String(n++).padStart(2,'0')+'-'+what+'-end')};
const pick=async(name)=>{for(let i=0;i<120;i++){const s=await state(),p=s.mapPlaces?.find(x=>x.screen===name)?.bounds;if(s.ready&&p){const x=p[0]+p[2]/2,y=p[1]+Math.min(p[3]/2,200);if(x>0&&x<1440&&y>40&&y<920){for(const type of ['mousePressed','mouseReleased'])await call('Input.dispatchMouseEvent',{type,x,y,button:'left',clickCount:1},v);console.log(T(),'picked',name);return true}if(i%20===0)console.log('outside',name,JSON.stringify(p),s.zoom)}await sleep(500)}console.log('NOT picked',name);return false};
const good=r=>r.condition==='current'&&(r.number===undefined||r.painted===r.number);
const chrome=async name=>{const s=await tab(app+page,1440,920);await sleep(6000);await shot(s,name);console.log(T(),name,'text',JSON.stringify((await call('Runtime.evaluate',{expression:"[document.body.innerText,...[...document.querySelectorAll('*')].filter(e=>e.shadowRoot).map(e=>e.shadowRoot.textContent.replace(/[^{}]*\\{[^{}]*\\}/g,''))].join(' | ').slice(0,500)"},s)).result.value));return s};
console.log('before',await code());
// A: the viewer never saw the page without the error
fs.writeFileSync(file,bad);await sleep(4000);console.log('A error, server',await code());const c=await chrome('chrome-error');
v=await tab(viewer,1440,920);await pick(main);await watch('A-error',60);
fs.writeFileSync(file,src);console.log(T(),'A repaired');await watch('A-repair',60,good);await shot(c,'chrome-repaired');console.log('server',await code());
// B: a good picture is there, another screen is open while the error comes, then the page is opened
await pick(other);await sleep(15000);fs.writeFileSync(file,bad);console.log(T(),'B error');await watch('B-other-open',20);await pick(main);await watch('B-error',45);
fs.writeFileSync(file,src);console.log(T(),'B repaired');await watch('B-repair',60,good);
process.exit();
J
set +e
cd $W/next; echo '{"widths":[1440]}' > dui.json; export HOME=$HOME/duihome; rm -rf $HOME; mkdir -p $HOME
D=$R/target/release/dui; $D map . > $OUT/logs/map.json 2> $OUT/logs/map.err; echo "map $?"; run=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $OUT/logs/map.json)
node_modules/.bin/next dev -H 127.0.0.1 -p 5981 > $OUT/logs/next.log 2>&1 & N=$!
curl -s -o /dev/null -w "page %{http_code}\n" --retry 60 --retry-connrefused --retry-delay 1 http://localhost:5981/dashboard/default
DUI_GPUI_WEB_DIR=$R/adapters/render-gpui/target/web $D serve "$run" --port 5976 --server http://localhost:5981 > $OUT/logs/serve.log 2>&1 < /dev/null & V=$!
curl -s -o /dev/null --retry 40 --retry-connrefused --retry-delay 1 http://127.0.0.1:5976/
timeout 900 node $W/look.mjs $OUT/pic "http://127.0.0.1:5976/?reports=all" http://localhost:5981 "$W/next/src/app/(main)/dashboard/default/_components/performance-overview.tsx"
kill $V $N; tail -n 5 $OUT/logs/serve.log; rm -f dui.json; true
