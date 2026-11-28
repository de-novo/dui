// Run only against disposable project copies. Observes the product's mounted shadow-DOM card.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import {spawn,execFileSync} from 'node:child_process';
import {chromium} from 'playwright-core';

const cfg=JSON.parse(fs.readFileSync(process.argv[2],'utf8'));
const file=path.join(cfg.project,cfg.file),original=fs.readFileSync(file,'utf8');
if(!original.includes(cfg.needle)) throw Error('Edit needle absent from '+cfg.file);
const dest=path.resolve(cfg.out);fs.mkdirSync(dest,{recursive:true});
const home=cfg.home??path.join(dest,'home');fs.mkdirSync(home,{recursive:true});
const env={...process.env,HOME:home,DUI_CHROMIUM:'/unavailable',DUI_HOT_TIMING:'1'};
const mapped=cfg.archive?{output:cfg.archive}:JSON.parse(execFileSync(cfg.binary,['map',cfg.project,...(cfg.mapArgs??[])],{env,encoding:'utf8',maxBuffer:512*1024*1024}));
const modelFile=path.join(mapped.output,'source-model.json'),modelBuf=fs.readFileSync(modelFile),model=JSON.parse(modelBuf);
const screen=cfg.screen??model.screens?.find(s=>s.route===cfg.route)?.id;
if(!screen)throw Error('Screen absent: '+JSON.stringify(model.screens?.slice(0,12).map(s=>[s.id,s.route])));
const server=spawn(cfg.binary,['serve',mapped.output],{env,stdio:['ignore','pipe','pipe']});
let logs='',stdout='';const traces=[];
server.stderr.on('data',chunk=>{logs+=chunk;let endl;while((endl=logs.indexOf('\n'))>=0){const s=logs.slice(0,endl);logs=logs.slice(endl+1);try{const t=JSON.parse(s);if(t.kind)traces.push(t)}catch{}}});
server.stdout.on('data',s=>stdout+=s);
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
let browser;
const rows=[];
try{
 let url;for(let i=0;i<200&&!url;i++){url=stdout.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];if(!url)await sleep(50)}
 if(!url)throw Error('serve URL missing');
 browser=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--disable-dev-shm-usage']});
 for(const v of cfg.widths??[1440,390]){
  const width=v,height=width===390?844:920;
  const page=await browser.newPage({viewport:{width,height},deviceScaleFactor:1});
  await page.addInitScript(()=>{
   const native=Response.prototype.json;window.__wire=[];
   Response.prototype.json=async function(...args){
    if(!this.url.includes('/api/source-model'))return native.apply(this,args);
    const text=await this.text(),start=performance.now(),doc=JSON.parse(text),parsed=performance.now();
    if(doc.kind==='patch'||doc.watch?.status==='ready')window.__wire.push({revision:doc.revision,kind:doc.kind,
     parseMs:parsed-start,parseEnd:performance.timeOrigin+parsed,ready:doc.watch?.status==='ready'});
    if(window.__wire.length>80)window.__wire.shift();return doc;
   };
  });
  const target=new URL(url);target.searchParams.set('view','overview');target.searchParams.set('screen',screen);target.searchParams.set('width',String(width));target.searchParams.set('height',String(height));
  if(cfg.state)target.searchParams.set('state',cfg.state);
  await page.goto(String(target));
  await page.waitForFunction(()=>window.__wire.some(e=>e.ready),{},{timeout:30000});
  await page.waitForFunction(()=>Array.from(document.querySelectorAll('.approximate-model-content')).some(h=>h.shadowRoot?.textContent),{},{timeout:30000});
  await page.evaluate(({screen,text})=>{
   const nodes=()=>[...document.querySelectorAll('.approximate-model-content')].map(h=>[h,h.closest('[data-id], [data-screen-id], .screen-card, .mobile-deck-card')]).filter(([h,c])=>h.shadowRoot&&c);
   const candidates=()=>nodes().sort(([,a],[,b])=>Number(b.dataset.id===screen||b.dataset.screenId===screen||b.classList.contains('selected'))-Number(a.dataset.id===screen||a.dataset.screenId===screen||a.classList.contains('selected')));
   window.__hit=(marker,pan=false)=>{
    for(const [host,card] of candidates()){
     const identity=card.closest('[data-id]')?.getAttribute('data-id')??card.dataset.screenId??card.getAttribute('title');
     if(identity&&identity!==screen&&!card.classList.contains('selected')&&card.dataset.selected!=='true'&&identity!==screen.replace(/^route:/,''))continue;
     const root=host.shadowRoot, walker=document.createTreeWalker(root,NodeFilter.SHOW_TEXT);
     for(let n=walker.nextNode();n;n=walker.nextNode()){
      const index=n.data.indexOf(marker);if(index<0||n.parentElement?.tagName==='STYLE')continue;
      const range=document.createRange();range.setStart(n,index);range.setEnd(n,index+marker.length);
      const rect=range.getBoundingClientRect();
      if(!(rect.width>0&&rect.height>0))continue;
      const x=rect.x+rect.width*.5,y=rect.y+rect.height*.5;
      const top=document.elementFromPoint(x,y);
      if(x>=0&&y>=0&&x<innerWidth&&y<innerHeight&&top&&card.contains(top))return true;
      if(pan && host.closest('.mobile-deck-card')) {n.parentElement.scrollIntoView({block:'center',inline:'nearest'});return false}
      const flow=host.closest('.react-flow__viewport');
      if(pan&&flow){
       const pane=flow.parentElement.getBoundingClientRect(),matrix=new DOMMatrix(getComputedStyle(flow).transform);
       matrix.e+=Math.min(innerWidth-20,pane.left+pane.width*.58)-x;
       matrix.f+=Math.min(innerHeight-80,pane.top+pane.height*.42)-y;
       flow.style.transform=matrix.toString();return false;
      }
     }
    }
    return false;
   };
   window.__startMarker=(marker,deadline)=>{
    window.__result=null;let done=false;const observers=[];
    const finish=()=>{for(const o of observers)o.disconnect()};
    const check=()=>{
     if(done||!window.__hit(marker))return;
     done=true;finish();
     const dom=performance.timeOrigin+performance.now();
     requestAnimationFrame(()=>requestAnimationFrame(()=>{
      window.__result={dom,paint:performance.timeOrigin+performance.now(),visible:window.__hit(marker)};
     }));
    };
    for(const [host] of candidates()){
     const o=new MutationObserver(check);o.observe(host.shadowRoot,{subtree:true,childList:true,characterData:true});observers.push(o);
    }
    const tick=()=>{if(!done){check();requestAnimationFrame(tick)}};requestAnimationFrame(tick);
    setTimeout(()=>{if(!done){done=true;finish();window.__result={visible:false}}},deadline);
   };
   window.__hit(text,true);
  },{screen,text:cfg.display??cfg.needle});
  const initial=await page.waitForFunction(t=>window.__hit(t,true),cfg.display??cfg.needle,{timeout:10000}).catch(()=>null);
  if(!initial)throw Error('Initial visible text missing: '+JSON.stringify(await page.evaluate(()=>[...document.querySelectorAll('.approximate-model-content')].slice(0,8).map(h=>({id:h.closest('[data-id]')?.dataset.id,title:h.closest('.screen-card,.mobile-deck-card')?.title,body:h.shadowRoot?.textContent?.replace(/^[\s\S]*?\}/,'').slice(-200)})))));
  const samples=[];
  for(let i=0;i<(cfg.edits??10);i++){
   const marker='Trace '+width+' '+String(i+1).padStart(2,'0');
   // Preserve the rest of the source token and any surrounding syntax.
   const next=original.replace(cfg.needle,cfg.needle.replace(cfg.display??cfg.needle,marker));
   if(next===original)throw Error('display must be inside source needle');
   await page.evaluate(({marker,timeout})=>window.__startMarker(marker,timeout),{marker,timeout:cfg.deadline??5000});
   const logStart=traces.length;
   fs.writeFileSync(file,next);
   const write=performance.timeOrigin+performance.now();
   const result=await page.waitForFunction(()=>window.__result,null,{timeout:(cfg.deadline??5000)+3000,polling:10}).then(h=>h.jsonValue());
   const wire=await page.evaluate(()=>window.__wire.filter(x=>x.kind==='patch').at(-1)??null);
   // Filter by revision and this edit, excluding previous long polls/snapshots.
   const tail=traces.slice(logStart), encode=tail.find(e=>e.kind==='trace-wire'&&e.revision===wire?.revision),edit=tail.find(e=>e.kind==='hot-edit');
   samples.push({i:i+1,visible:result.visible,revision:wire?.revision??null,
    totalMs:result.visible?result.paint-write:null,saveToDomMs:result.visible?result.dom-write:null,
    domToSecondRafMs:result.visible?result.paint-result.dom:null,parseToDomMs:result.visible&&wire&&wire.parseEnd>=write?result.dom-wire.parseEnd:null,
    watchScanMs:edit?.scanMs??null,extractMs:edit?.extractionMs??null,diffMs:edit?.diffMs??null,projectionMs:edit?.projectionMs??null,publishMs:edit?.publishMs??null,
    encodeMs:encode?.encodeMs??null,wireBytes:encode?.wireBytes??null,parseMs:encode?wire.parseMs:null,
    paired:!!encode&&!!edit&&!!result.visible,parsedFiles:edit?.parsedFiles?.length??null,reusedFiles:edit?.reusedFiles??null});
   await sleep(150);
  }
  await page.screenshot({path:path.join(dest,'visible-'+width+'.png')});
  rows.push({width,height,samples});
  fs.writeFileSync(path.join(dest,'result.json'),JSON.stringify({label:cfg.label,sourceFile:cfg.file,screen,modelSha256:crypto.createHash('sha256').update(modelBuf).digest('hex'),modelBytes:modelBuf.length,chrome:browser.version(),rows},null,2));
  await page.close();
  fs.writeFileSync(file,original);await sleep(1000);
 }
} finally {
 fs.writeFileSync(file,original);await browser?.close();server.kill();
}
