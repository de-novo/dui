# Chrome's answer to each cause of a difference between the two documents, at the size and time of the comparison.
export npm_config_fund=false npm_config_audit=false COREPACK_ENABLE_STRICT=0 DUI_SKIP_CANVAS=1 npm_config_manage_package_manager_versions=false PNPM_CONFIG_MANAGE_PACKAGE_MANAGER_VERSIONS=false CARGO_PROFILE_DEV_DEBUG=0
R=$PWD; W=$HOME/apps; B=$HOME/r; mkdir -p $W $B/pr $OUT/logs; echo "head $(git rev-parse HEAD)"; google-chrome --version
cat > $B/pr/index.html <<'T'
<!doctype html><html><head><noscript><link rel="stylesheet" href="x.css"></noscript></head><body><script>document.documentElement.setAttribute("data-hook",(()=>{const O={},D=document,t=(k,f)=>{try{O[k]=f()}catch(e){O[k]='! '+e.message}};
const rec=f=>{const c=D.createElement('canvas');D.body.append(c);const m=new MutationObserver(()=>{});m.observe(c,{attributes:true,attributeOldValue:true});f(c);const r=m.takeRecords().map(r=>r.attributeName+':'+r.oldValue);c.remove();return r};
t('canvas width=width',()=>rec(c=>{c.width=c.width}));t('canvas height=height',()=>rec(c=>{c.height=c.height}));t('canvas 0 twice',()=>rec(c=>{c.width=0;c.width=0}));
t('canvas both 0',()=>rec(c=>{c.height=c.height;c.width=c.width;c.height=0;c.width=0}));
t('defaultView is window',()=>D.defaultView===window);t('same own function',()=>{const g=window.getComputedStyle;window.getComputedStyle=function(){return 1};const r=[D.defaultView.getComputedStyle===window.getComputedStyle,D.defaultView.getComputedStyle(D.body)===1];window.getComputedStyle=g;return r});
D.body.insertAdjacentHTML('beforeend','<div id=o style="position:relative;width:200px;height:50px"><div id=i style="width:60px;height:20px"><b id=s>x</b></div></div><div id=n style="display:none"></div>');const i=D.getElementById('i');
t('offsetParent inside positioned',()=>i.offsetParent&&i.offsetParent.id);t('offsetParent of plain in body',()=>D.getElementById('o').offsetParent&&D.getElementById('o').offsetParent.localName);t('offsetParent display none',()=>String(D.getElementById('n').offsetParent));t('offsetParent detached',()=>String(D.createElement('div').offsetParent));
const q=D.createElement('div');q.style.width='10px';
t('detached rect',()=>JSON.stringify(q.getBoundingClientRect()));t('detached computed',()=>[getComputedStyle(q).width,getComputedStyle(q).height,getComputedStyle(q).display]);
t('computed',()=>['width','height'].map(k=>getComputedStyle(i)[k]));t('style number',()=>{const e=D.createElement('p');e.style.transform='translateY(19.93812345px)';return [e.style.transform,e.getAttribute('style')]});
t('framer number',()=>{const e=D.createElement('p');e.setAttribute('style','transform: translateY(19.93812345px)');return e.getAttribute('style')});

const cv=D.createElement('canvas');D.body.append(cv);t('canvas computed',()=>[getComputedStyle(cv).width,getComputedStyle(cv).height]);
const au=D.createElement('div');au.innerHTML='<p>text</p>';D.body.append(au);t('auto box computed',()=>[getComputedStyle(au).width,getComputedStyle(au.firstChild).height]);
const st=(css)=>{const e=D.createElement('p');e.style.cssText=css;return e.getAttribute('style')};
t('clip',()=>[st('clip:rect(0 0 0 0)'),st('position:absolute;border:0;height:1px;margin:-1px;padding:0;width:1px;clip:rect(0 0 0 0);overflow:hidden;white-space:nowrap;word-wrap:normal')]);
t('outline',()=>{const e=D.createElement('p');e.style.outline='none';return [st('outline:none'),e.getAttribute('style'),e.style.outline]});
t('font',()=>{const f='system-ui,"Segoe UI",Roboto,Helvetica,Arial,sans-serif,"Apple Color Emoji","Segoe UI Emoji"',e=D.createElement('p');e.style.fontFamily=f;D.body.append(e);return [e.getAttribute('style'),getComputedStyle(e).fontFamily]});
t('min max',()=>{const e=D.createElement('p');Object.assign(e.style,{minHeight:'0px',maxHeight:'100%',height:'auto',minWidth:'0px',maxWidth:'100%',width:'auto'});return e.getAttribute('style')});
t('translate',()=>st('transform:translate(0px, 0px)'));
t('noscript',()=>[...D.querySelector('noscript').childNodes].map(n=>n.nodeName));
t('StorageEvent',()=>{const e=new StorageEvent('storage',{key:'a',storageArea:localStorage});return e.storageArea===localStorage});
t('digits',()=>['translateY(19.93812345px)','translateX(123.456789px)','scale(0.123456789)','rotate(12.3456789deg)'].map(x=>{const e=D.createElement('p');e.style.transform=x;return e.style.transform}).concat(['left','opacity','width'].map((k,i)=>{const e=D.createElement('p');e.style[k]=['12.3456789px','0.123456789','1234.56789px'][i];return e.style[k]})));
return JSON.stringify(O)})())</script></body></html>
T
cat > $B/hook.html <<'T'
<script>(()=>{const L=[],D=document,path=n=>{const p=[];for(;n&&n.nodeType===1;n=n.parentNode)p.unshift(n.localName+(n.id?'#'+n.id:''));return p.join('>')};
const take=rs=>{for(const r of rs)L.push(['A',path(r.target),r.attributeName,r.oldValue,r.target.getAttribute(r.attributeName),r.target.isConnected])};
const M=new MutationObserver(take);M.observe(D.documentElement,{attributes:true,attributeOldValue:true,subtree:true});
const C={},hit=(k,e)=>{const s=(new Error).stack.split('\n').slice(3,7).map(x=>x.replace(/^\s*at /,'').replace(/\(?\S*\/([^\/]+)\)?$/,'$1')).join(' < ');const q=k+' | '+s;C[q]=(C[q]||0)+1};
for(const k of ['offsetTop','offsetLeft']){const d=Object.getOwnPropertyDescriptor(HTMLElement.prototype,k);Object.defineProperty(HTMLElement.prototype,k,{...d,get(){hit(k);return d.get.call(this)}})}
const g=window.getComputedStyle;window.getComputedStyle=function(...a){hit('getComputedStyle');return g.apply(window,a)};
const P=CSSStyleDeclaration.prototype,v=P.getPropertyValue;P.getPropertyValue=function(n){if(n==='width'||n==='height')hit('getPropertyValue '+n+' = '+v.call(this,n));return v.call(this,n)};
setTimeout(()=>{take(M.takeRecords());M.disconnect();window.__log=JSON.stringify({L,C});D.documentElement.setAttribute('data-hook',window.__log)},9000)})()</script>
T
set +e
cargo build --locked -p dui-check --example showcase > $OUT/logs/show.log 2>&1
show(){ cd $R; timeout 1500 target/debug/examples/showcase prepare --root $W --build $1 > $OUT/logs/$1.log 2>&1; echo "$1 $? $(git -C $W/$1 rev-parse HEAD)"; }
npm install --prefix $W/pn12 pnpm@12.18.0 > /dev/null 2>&1; (export PATH=$W/pn12/node_modules/.bin:$PATH; show solid-codeimage); show svelte-vite-takeka
(git init -q $W/vue; cd $W/vue; git fetch -q --depth=1 https://github.com/Whbbit1999/shadcn-vue-admin.git 8979c8e0b454b72071dde2d5d304e917ac142234 && git checkout -q -f FETCH_HEAD; npx -y pnpm@11.28.11 install --frozen-lockfile; node_modules/.bin/vite build) > $OUT/logs/vue.log 2>&1
cd $R; node -e 'for(const p of require("./scripts/showcase-projects.json").projects)if(["solid-codeimage","svelte-vite-takeka"].includes(p.key))console.log(p.key,p.subdir,p.staticSubdir)' | while read -r k s d; do cp -a $W/$k/$s/$d $B/$k; done; cp -a $W/vue/dist $B/vue; ls $B
cat > $B/run.mjs <<'T'
import {spawn} from 'node:child_process';import fs from 'node:fs';import http from 'node:http';import os from 'node:os';import path from 'node:path';
const B=process.argv[2],T={'.html':'text/html; charset=utf-8','.js':'text/javascript','.css':'text/css','.svg':'image/svg+xml','.png':'image/png','.woff2':'font/woff2','.json':'application/json','.wasm':'application/wasm'},hook=fs.readFileSync(B+'/hook.html','utf8');
const serve=(d,port,h)=>http.createServer((q,s)=>{const p=path.normalize(decodeURIComponent(new URL(q.url,'http://x').pathname));let a=path.join(B,d,p);if(!fs.existsSync(a)||!fs.statSync(a).isFile())a=path.join(B,d,'index.html');s.writeHead(200,{'content-type':T[path.extname(a)]??'application/octet-stream'});let b=fs.readFileSync(a);if(h&&a.endsWith('index.html')){const t=b.toString(),i=t.match(/<head[^>]*>/);b=t.slice(0,i.index+i[0].length)+hook+t.slice(i.index+i[0].length)}s.end(b)}).listen(port,'127.0.0.1');
serve('pr',7001);serve('svelte-vite-takeka',7002,1);serve('solid-codeimage',7003,1);serve('vue',7004);
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),b=spawn('google-chrome',['--headless=new','--remote-debugging-port=0','--user-data-dir='+fs.mkdtempSync(os.tmpdir()+'/c-'),'--no-sandbox','about:blank'],{stdio:['ignore','ignore','pipe']});process.on('exit',()=>b.kill());
const ws=await new Promise(ok=>{let t='';b.stderr.on('data',d=>{t+=d;const m=t.match(/ws:\S+/);if(m)ok(m[0])})}),k=new WebSocket(ws);await new Promise(r=>k.onopen=r);let n=0;const w=new Map(),err=[];
k.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){w.get(m.id)?.(m);w.delete(m.id)}else if(m.method==='Runtime.exceptionThrown')err.push(m.params.exceptionDetails.exception?.description?.slice(0,300));else if(m.method==='Runtime.consoleAPICalled'&&m.params.type==='error')err.push(JSON.stringify(m.params.args.map(a=>a.description??a.value)).slice(0,300))};
const call=(method,params={},sessionId)=>new Promise((ok,no)=>{w.set(++n,m=>m.error?no(Error(method+m.error.message)):ok(m.result));k.send(JSON.stringify({id:n,method,params,sessionId}))});
const LOG='document.documentElement.dataset.hook',V=`JSON.stringify({w:[innerWidth,document.documentElement.clientWidth],now:new Date().toISOString(),font:[...new Set([...document.querySelectorAll('[font-family]')].map(e=>e.getAttribute('font-family')))],outline:[...new Set([...document.querySelectorAll('[style*=outline]')].map(e=>e.getAttribute('style')))].slice(0,5)})`;
const out={};for(const [name,url,wait,ask] of [['probe','http://127.0.0.1:7001/',1500,LOG],['takeka','http://127.0.0.1:7002/',13000,LOG],['codeimage','http://127.0.0.1:7003/',13000,LOG],['vue /','http://127.0.0.1:7004/',6000,V],['vue /dashboard','http://127.0.0.1:7004/dashboard',6000,V],['vue /settings/appearance','http://127.0.0.1:7004/settings/appearance',6000,V],['vue /settings/notifications','http://127.0.0.1:7004/settings/notifications',6000,V]]){
const {browserContextId}=await call('Target.createBrowserContext'),{targetId}=await call('Target.createTarget',{url:'about:blank',browserContextId}),{sessionId:s}=await call('Target.attachToTarget',{targetId,flatten:true});await call('Emulation.setDeviceMetricsOverride',{width:1440,height:920,deviceScaleFactor:1,mobile:false},s);await call('Emulation.setTimezoneOverride',{timezoneId:'Asia/Seoul'},s);await call('Page.enable',{},s);await call('Runtime.enable',{},s);
await call('Page.addScriptToEvaluateOnNewDocument',{source:`{const D=Date,at=performance.now(),now=()=>1735689600000+Math.floor(performance.now()-at);globalThis.Date=class extends D{constructor(...a){a.length?super(...a):super(now())}static now(){return now()}}}`},s);
err.length=0;await call('Page.navigate',{url},s);await sleep(wait);const v=(await call('Runtime.evaluate',{returnByValue:true,expression:ask},s)).result.value;out[name]={value:v&&JSON.parse(v),errors:[...err]};console.log(name,v?'read':'NOTHING',err.length,'errors');await call('Target.closeTarget',{targetId})}
fs.writeFileSync(process.argv[3]+'/chrome.json',JSON.stringify(out,null,1));process.exit(Object.values(out).every(o=>o.value)?0:1);
T
timeout 300 node $B/run.mjs $B $OUT
