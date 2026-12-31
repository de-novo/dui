# Three small pages in the browser viewer: two use a browser API that dui does not have, one only asks for it, before and after.
export npm_config_fund=false npm_config_audit=false CARGO_PROFILE_DEV_DEBUG=0 DUI_SKIP_CANVAS=1
R=$PWD; mkdir -p $OUT/logs $OUT/pic; echo "head $(git rev-parse HEAD)"; export CHROME=$(command -v google-chrome); $CHROME --version
git fetch -q --unshallow origin 2>/dev/null || true; git worktree add -q $HOME/base c68fc5d6e80bc8fcd6111b4efac1682c801f244c
command -v trunk || cargo install trunk --version '=0.22.2' --locked > $OUT/logs/trunk.log 2>&1
for v in base head; do R1=$R; [ $v = base ] && R1=$HOME/base; (cd $R1; npm ci > $OUT/logs/npm-$v.log 2>&1; cargo run --locked -p dui-check -- gpui-web-build --viewer) > $OUT/logs/web-$v.log 2>&1 || { echo "web $v failed"; tail -n 15 $OUT/logs/web-$v.log; }; (cd $R1; cargo build --locked -p dui) > $OUT/logs/dui-$v.log 2>&1; echo "$v $(date +%T)"; done
P=$HOME/site; mkdir -p $P; cat > $P/page.css <<'C'
body{font:16px/1.6 sans-serif;margin:0;padding:24px;background:#faf9f5;color:#222}h1{font-size:22px}.note{background:#fff;border:1px solid #ddd;border-radius:8px;padding:16px;margin:16px 0;max-width:620px}.cover{filter:blur(7px)}.tag{background:#e6e4dc;border-radius:6px;padding:1px 6px}input{font:inherit}
C
H='<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><link rel="stylesheet" href="page.css"><title>'
N='<p><a href="index.html">Notes</a> <a href="map.html">Map</a> <a href="account.html">Account</a></p>'
echo 'document.querySelector("#said").textContent="Reminder at 18:00";try{new Notification("Water the plants")}catch(e){}' > $P/notes.js
echo 'const c=document.querySelector("canvas").getContext("webgl");document.querySelector("#said").textContent=c?"Map ready":"The map needs 3D drawing"' > $P/map.js
echo 'document.querySelector("#said").textContent="Notification" in window?"Reminders can be switched on":"Reminders are off"' > $P/account.js
echo "$H Notes</title></head><body><h1>Notes</h1>$N<div class=note>Water the plants on the balcony</div><div class=note id=said></div><script src=notes.js></script></body></html>" > $P/index.html
echo "$H Map</title></head><body><h1>Map</h1>$N<canvas width=320 height=160 class=note></canvas><div class=note id=said></div><script src=map.js></script></body></html>" > $P/map.html
echo "$H Account</title></head><body><h1>Account</h1>$N<div class=note>Your plan ends in March</div><div class=note id=said></div><script src=account.js></script></body></html>" > $P/account.html
cat > $HOME/look.mjs <<'J'
import {spawn} from 'node:child_process';import fs from 'node:fs';import os from 'node:os';
const [,,out,viewer,tag]=process.argv,sleep=ms=>new Promise(r=>setTimeout(r,ms));fs.mkdirSync(out+'/film-'+tag,{recursive:true});
const dir=fs.mkdtempSync(os.tmpdir()+'/look-'),b=spawn(process.env.CHROME,['--headless=new','--remote-debugging-port=0',`--user-data-dir=${dir}`,'--no-sandbox','--enable-unsafe-swiftshader','--use-angle=swiftshader','--hide-scrollbars','about:blank'],{stdio:['ignore','ignore','pipe']});
const ws=await new Promise(ok=>{let t='';b.stderr.on('data',d=>{t+=d;const m=t.match(/ws:\S+/);if(m)ok(m[0])})}),sock=new WebSocket(ws);await new Promise(r=>sock.onopen=r);let id=0;const wait=new Map();
sock.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){wait.get(m.id)?.(m);wait.delete(m.id)}};process.on('exit',()=>b.kill());
const call=(method,params={},sessionId)=>new Promise((ok,no)=>{wait.set(++id,m=>m.error?no(Error(method+m.error.message)):ok(m.result));sock.send(JSON.stringify({id,method,params,sessionId}))});
let v;const shot=async name=>fs.writeFileSync(`${out}/${name}.png`,Buffer.from((await call('Page.captureScreenshot',{format:'png'},v)).data,'base64'));
const state=async()=>JSON.parse((await call('Runtime.evaluate',{expression:"document.documentElement?.dataset.duiGpui||'{}'"},v)).result.value??'{}');
for(const [w,h] of [[1440,920],[390,844]]){const {targetId}=await call('Target.createTarget',{url:'about:blank'});({sessionId:v}=await call('Target.attachToTarget',{targetId,flatten:true}));await call('Page.enable',{},v);await call('Emulation.setDeviceMetricsOverride',{width:w,height:h,deviceScaleFactor:1,mobile:false},v);await call('Page.navigate',{url:viewer},v);
 let f=0,s={};for(let i=0;i<120;i++){s=await state();if(s.ready&&s.mapPlaces?.length)break;await sleep(500)}
 console.log(tag,w,'ready',s.ready,'places',JSON.stringify(s.mapPlaces)?.slice(0,900));
 const film=async n=>{for(let i=0;i<n;i++){if(w===1440)await shot(`film-${tag}/${String(f++).padStart(3,'0')}`);await sleep(120)}};await film(8);await sleep(4000);await shot(`${tag}-map-${w}`);
 for(const [i,p] of (await state()).mapPlaces?.entries()??[]){const q=(await state()).mapPlaces?.find(x=>x.screen===p.screen)?.bounds;if(!q)continue;const x=q[0]+q[2]/2,y=q[1]+Math.min(q[3]/2,200);if(!(x>0&&x<w&&y>40&&y<h)){console.log(tag,w,'outside',p.screen,JSON.stringify(q));continue}
  for(const type of ['mousePressed','mouseReleased'])await call('Input.dispatchMouseEvent',{type,x,y,button:'left',clickCount:1},v);await film(14);await sleep(3000);await shot(`${tag}-${i}-${w}`);console.log(tag,w,i,p.screen,JSON.stringify((await state()).live??null).slice(0,600))}
 await call('Target.closeTarget',{targetId})}
process.exit();
J
set +e; export HOME=$HOME/duihome; mkdir -p $HOME; H0=${HOME%/duihome}; I=0
for v in base head; do R1=$R; [ $v = base ] && R1=$H0/base; Q=$R1/target/debug/dui; T=$((5970+I)); I=$((I+1)); (cd $P; $Q map . > $OUT/logs/map-$v.json 2> $OUT/logs/map-$v.err); echo "map $v $?"; grep -o "Not supported here[^\"]*\|On http[^\"]*" -r $P/.dui $OUT/logs/map-$v.json 2>/dev/null | sort -u | head -n 8 || true; run=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $OUT/logs/map-$v.json)
(cd $P; DUI_GPUI_WEB_DIR=$R1/adapters/render-gpui/target/web exec $Q serve "$run" --port $T) > $OUT/logs/serve-$v.log 2>&1 < /dev/null & V=$!
curl -s -o /dev/null --retry 40 --retry-connrefused --retry-delay 1 http://127.0.0.1:$T/; timeout 400 node $H0/look.mjs $OUT/pic "http://127.0.0.1:$T/?reports=all" $v; case "$(tr '\0' ' ' < /proc/$V/cmdline)" in *serve*) kill -TERM $V;; esac; tail -n 3 $OUT/logs/serve-$v.log; done
command -v ffmpeg >/dev/null || sudo apt-get install -y -q ffmpeg > $OUT/logs/ff.log 2>&1
for v in base head; do ffmpeg -loglevel error -y -framerate 6 -i $OUT/pic/film-$v/%03d.png -vf "scale=960:-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse" $OUT/pic/film-$v.gif; ffmpeg -loglevel error -y -framerate 6 -i $OUT/pic/film-$v/%03d.png -pix_fmt yuv420p $OUT/pic/film-$v.mp4; rm -rf $OUT/pic/film-$v; done; ls -la $OUT/pic; true
