# The scroll height of a list of messages before and after a change, beside Chrome, at both sizes; then the tests.
trap 'c=$?; j=$(jobs -p); [ -z "$j" ] || kill $j 2>/dev/null; exit $c' EXIT  # servers of this job would keep the step open
export NEXT_TELEMETRY_DISABLED=1 npm_config_fund=false npm_config_audit=false COREPACK_ENABLE_STRICT=0 DUI_SKIP_CANVAS=1 npm_config_manage_package_manager_versions=false PNPM_CONFIG_MANAGE_PACKAGE_MANAGER_VERSIONS=false CARGO_PROFILE_DEV_DEBUG=0
R=$PWD; W=$HOME/app; NEW=$(git rev-parse HEAD); H0=$HOME; mkdir -p $W $OUT/logs $OUT/pic $OUT/m; echo "head $(git rev-parse HEAD)"
(sudo apt-get update && sudo apt-get install -y --no-install-recommends build-essential fonts-dejavu-core pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers) > $OUT/logs/apt.log 2>&1
(cd $W; git init -q .; git fetch -q --depth=1 https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc; git checkout -q -f FETCH_HEAD; ls -d nextjs* || true) 
A=$(dirname $(cd $W; find . -name "next.config.*" -not -path "*/node_modules/*" | head -1)); A=$(cd $W/$A; pwd); echo "app ${A#$HOME/}"
(cd $A; npx -y pnpm@10.33.2 install --frozen-lockfile; node_modules/.bin/next build) > $OUT/logs/app.log 2>&1; tail -3 $OUT/logs/app.log; date +%T
cd $R; { for v in 1 0; do if [ $v = 0 ]; then git fetch -q --depth=1 origin 04e8b3f7727c51921d65f952116eab50e7069fc5; git checkout -q -f FETCH_HEAD; fi; cargo build --locked -p dui; cp target/debug/dui $HOME/dui$v; done; git checkout -q -f $NEW; } > $OUT/logs/dui.log 2>&1; date +%T
cargo build --locked --manifest-path apps/desktop/Cargo.toml > $OUT/logs/desk.log 2>&1; K=$(ls apps/desktop/target/debug/dui-desktop); date +%T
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
const v=(await call('Runtime.evaluate',{returnByValue:true,expression:`[...document.querySelectorAll('[style]')].filter(e=>/min-(width|height|size)/.test(e.getAttribute('style'))).map(e=>[e.getAttribute('style').slice(0,90),...['x','y','width','height'].map(k=>Math.round(e.getBoundingClientRect()[k]))])`},s)).result.value;console.log(p,w,JSON.stringify(v));
console.log('CHROME',p,w,(await call('Runtime.evaluate',{returnByValue:true,expression:`JSON.stringify([...document.querySelectorAll('main *')].filter(e=>/auto|scroll/.test(getComputedStyle(e).overflowY)).map(e=>[e.className.slice(0,60),e.scrollTop,e.scrollHeight,e.clientHeight,e.scrollWidth]))`},s)).result.value)}
process.exit();
T
P=$(cd $A; node_modules/.bin/next start -p 5990 > $OUT/logs/next.log 2>&1 & echo $!); curl -s -o /dev/null -w "chat %{http_code}\n" --retry 40 --retry-connrefused --retry-delay 1 http://127.0.0.1:5990/chat
google-chrome --version; timeout 120 node $HOME/shot.mjs http://127.0.0.1:5990 $OUT/pic; kill $P || true
cd $A; echo '{"widths":[1440]}' > dui.json; export HOME=$HOME/h; mkdir -p $HOME; U=$(dirname $HOME)
timeout 1500 $U/dui0 map . > $OUT/logs/map.json 2> $OUT/logs/map.err || { tail -5 $OUT/logs/map.err; exit 1; }
run=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $OUT/logs/map.json); case $run in /*) ;; *) run=$A/$run;; esac
ls $run; date +%T; : > $U/list; bad=0
for w in 1440 390; do h=$([ $w = 390 ] && echo 844 || echo 920); for v in 0 1; do n=$([ $v = 1 ] && echo new || echo old); for p in chat mail; do k=$p-$w-$n
 rm -rf $HOME/.dui/cache/layout-answers $HOME/.dui/cache/executed-expansion # no build may start with the answers of the other
 $U/dui$v --offline expand $run/source-model.json --component "next-app-router:/$p#route" --inputs $run/source-inputs.json --execute --width $w --height $h --out $run/$k.json --omit-expansion-report --execution-report $OUT/m/$k-report.json > $OUT/logs/$k.json 2> $OUT/logs/$k.err || { bad=1; tail -3 $OUT/logs/$k.err; }
 python3 -I -c 'import json,sys;e=json.load(open(sys.argv[1])).get("execution") or {};print(sys.argv[2],e.get("status"),str(e.get("reason") or "")[:300])' $OUT/logs/$k.json $k || bad=1

 python3 -I - $OUT/m/$k-report.json $k <<'J'
import collections,json,sys
r=json.load(open(sys.argv[1]))['measurementReads']['reads']
for a in ('scrollHeight','scrollWidth'): print('READS',sys.argv[2],a,collections.Counter(x['status'] for x in r if x['api']==a),sorted({str((x['xpath'][-60:],x['status'],x.get('answer'),str(x.get('reason'))[:80])) for x in r if x['api']==a})[:8])
J
 cp $run/$k.json $OUT/m/; printf '%s\t%s\t%s\t%s\n' $run/$k.json $OUT/pic/$k.png $w $h >> $U/list; done; done; done; date +%T
cd $R; $R/$K --draw-cards $U/list > $OUT/logs/draw.log 2>&1 || bad=1; for f in $OUT/pic/*.json; do echo "$(basename $f) $(head -c 400 $f)"; done
for p in chat mail; do for w in 1440 390; do cmp $OUT/pic/$p-$w-old.png $OUT/pic/$p-$w-new.png && echo "$p $w same file" || true; done; done; ls -l $OUT/pic
set +e; export HOME=$H0; cd $R; cargo test --locked -p dui-layout-reads > $OUT/logs/reads.log 2>&1; grep -E "test result|FAILED|panicked" $OUT/logs/reads.log
cargo test --locked --no-fail-fast -p dui --lib --test browserless_expand_cli > $OUT/logs/cli.log 2>&1; grep -E "test result|FAILED|panicked" $OUT/logs/cli.log
sed -i 's/if has_text \&\& !self.contained_texts.contains(&child) {/if has_text {/' crates/dui-layout-reads/src/scroll_extent.rs; git diff --stat; cargo test --locked -p dui-layout-reads contained_text 2>&1 | grep -E "^test |test result"; cargo test --locked -p dui --test browserless_expand_cli scrolled_text 2>&1 | grep -E "^test |left|right|test result" | cut -c1-200; git checkout -q -f .
cargo clippy --locked -p dui-layout-reads -p dui --all-targets -- -D warnings > $OUT/logs/clippy.log 2>&1; echo "clippy $?"; tail -5 $OUT/logs/clippy.log; exit $bad
