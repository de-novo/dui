# Two screens of a public app: dui's picture from each document of the worker, beside Chrome, at both sizes.
export NEXT_TELEMETRY_DISABLED=1 npm_config_fund=false npm_config_audit=false COREPACK_ENABLE_STRICT=0 DUI_SKIP_CANVAS=1 npm_config_manage_package_manager_versions=false PNPM_CONFIG_MANAGE_PACKAGE_MANAGER_VERSIONS=false CARGO_PROFILE_DEV_DEBUG=0
R=$PWD; W=$HOME/app; mkdir -p $W $OUT/logs $OUT/pic $OUT/m; echo "head $(git rev-parse HEAD)"
(sudo apt-get update && sudo apt-get install -y --no-install-recommends build-essential fonts-dejavu-core pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers) > $OUT/logs/apt.log 2>&1
(cd $W; git init -q .; git fetch -q --depth=1 https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc; git checkout -q -f FETCH_HEAD; ls -d nextjs* || true) 
A=$(dirname $(cd $W; find . -name "next.config.*" -not -path "*/node_modules/*" | head -1)); A=$(cd $W/$A; pwd); echo "app ${A#$HOME/}"
(cd $A; npx -y pnpm@10.33.2 install --frozen-lockfile; node_modules/.bin/next build) > $OUT/logs/app.log 2>&1; tail -3 $OUT/logs/app.log; date +%T
cd $R; for v in 0 1; do DUI_RUST_DOM=$v cargo build --locked -p dui; cp target/debug/dui $HOME/dui$v; done > $OUT/logs/dui.log 2>&1; date +%T
cargo build --locked --manifest-path apps/desktop/Cargo.toml > $OUT/logs/desk.log 2>&1; K=$(ls apps/desktop/target/debug/dui-desktop); date +%T
cat > $HOME/one.py <<'T'
# one.py RUN ROUTE OUT: the model of one screen, its component first
import json,sys
run,route,out=sys.argv[1:]; m=json.load(open(run+'/expanded-model.json')); s=[x for x in m['screens'] if x.get('route')==route]
print(route,'screens',len(s),[ (k,s[0][k]) for k in s[0] if isinstance(s[0][k],(str,int))] if s else [x.get('route') for x in m['screens']])
c=m['components']; name=s[0]['component']
t=json.dumps(c[name] if isinstance(c,dict) else [x for x in c if name in (x.get('id'),x.get('name'))])
print('  size',len(t),'minWidth',t.count('"minWidth"'),'maxWidth',t.count('"maxWidth"'),'textarea/inputs',t.count('"input"'))
m['screens']=s[:1]; m['components']=({name:c[name]} if isinstance(c,dict) else [x for x in c if name in (x.get('id'),x.get('name'))])
json.dump(m,open(out,'w'))
T
cat > $HOME/shot.mjs <<'T'
// shot.mjs BASE OUT: Chrome's pictures of both screens at both sizes
import {spawn} from 'node:child_process';import fs from 'node:fs';import os from 'node:os';
const [,,base,out]=process.argv,sleep=ms=>new Promise(r=>setTimeout(r,ms)),dir=fs.mkdtempSync(os.tmpdir()+'/c-');
const b=spawn('google-chrome',['--headless=new','--remote-debugging-port=0',`--user-data-dir=${dir}`,'--no-sandbox','--hide-scrollbars','about:blank'],{stdio:['ignore','ignore','pipe']});process.on('exit',()=>b.kill());
const ws=await new Promise(ok=>{let t='';b.stderr.on('data',d=>{t+=d;const m=t.match(/ws:\S+/);if(m)ok(m[0])})}),sock=new WebSocket(ws);await new Promise(r=>sock.onopen=r);let id=0;const wait=new Map();
sock.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){wait.get(m.id)?.(m);wait.delete(m.id)}};
const call=(method,params={},sessionId)=>new Promise((ok,no)=>{wait.set(++id,m=>m.error?no(Error(method+m.error.message)):ok(m.result));sock.send(JSON.stringify({id,method,params,sessionId}))});
for(const [w,h] of [[1440,920],[390,844]])for(const p of ['chat','mail']){const {targetId}=await call('Target.createTarget',{url:'about:blank'}),{sessionId:s}=await call('Target.attachToTarget',{targetId,flatten:true});await call('Emulation.setDeviceMetricsOverride',{width:w,height:h,deviceScaleFactor:1,mobile:false},s);await call('Page.enable',{},s);await call('Page.navigate',{url:`${base}/${p}`},s);await sleep(6000);
fs.writeFileSync(`${out}/${p}-${w}-chrome.png`,Buffer.from((await call('Page.captureScreenshot',{format:'png'},s)).data,'base64'));
const v=(await call('Runtime.evaluate',{returnByValue:true,expression:`[...document.querySelectorAll('[style]')].filter(e=>/min-(width|height|size)/.test(e.getAttribute('style'))).map(e=>[e.getAttribute('style').slice(0,90),...['x','y','width','height'].map(k=>Math.round(e.getBoundingClientRect()[k]))])`},s)).result.value;console.log(p,w,JSON.stringify(v))}
process.exit();
T
P=$(cd $A; node_modules/.bin/next start -p 5990 > $OUT/logs/next.log 2>&1 & echo $!); curl -s -o /dev/null -w "chat %{http_code}\n" --retry 40 --retry-connrefused --retry-delay 1 http://127.0.0.1:5990/chat
google-chrome --version; timeout 120 node $HOME/shot.mjs http://127.0.0.1:5990 $OUT/pic; kill $P || true
: > $HOME/list; for w in 1440 390; do h=$([ $w = 390 ] && echo 844 || echo 920); for v in 0 1; do n=$([ $v = 1 ] && echo rust || echo jsdom)
 cd $A; echo "{\"widths\":[$w]}" > dui.json; export DUI_NO_CACHE=1; H=$HOME/h$w$v; mkdir -p $H
 HOME=$H timeout 1500 $HOME/dui$v map . > $OUT/logs/map-$w-$n.json 2> $OUT/logs/map-$w-$n.err || { tail -5 $OUT/logs/map-$w-$n.err; exit 1; }
 run=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $OUT/logs/map-$w-$n.json); case $run in /*) ;; *) run=$A/$run;; esac
 for p in chat mail; do echo "$w $n"; python3 -I $HOME/one.py $run /$p $run/one-$p.json; cp $run/one-$p.json $OUT/m/$p-$w-$n.json; printf '%s\t%s\t%s\t%s\n' $run/one-$p.json $OUT/pic/$p-$w-$n.png $w $h >> $HOME/list; done; date +%T; done; done
cd $R; $R/$K --draw-cards $HOME/list > $OUT/logs/draw.log 2>&1 || { tail $OUT/logs/draw.log; exit 1; }; tail -c 1500 $OUT/logs/draw.log
for p in chat mail; do for w in 1440 390; do cmp $OUT/pic/$p-$w-jsdom.png $OUT/pic/$p-$w-rust.png && echo "$p $w same file" || true; done; done; ls -l $OUT/pic
