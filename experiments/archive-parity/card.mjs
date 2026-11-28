// Render archive-only inputs through the pinned production card renderer in an isolated viewport.
import fs from 'node:fs';
import path from 'node:path';
import { createServer } from 'node:http';
import { chromium } from 'playwright-core';

const [archive, component, url, out, bundle, overlay] = process.argv.slice(2);
const app = createServer((req, res) => {
  const pathname = new URL(req.url, 'http://localhost').pathname;
  if (pathname === '/') return res.end('<!doctype html><meta charset="utf-8"><style>*{box-sizing:border-box}body{margin:0;background:white}</style><div id="host"></div>');
  if (pathname === '/bundle.js') return res.end(fs.readFileSync(bundle));
  const name = path.basename(pathname);
  const prefix = pathname.split('/')[1];
  if (!['390','1440'].includes(prefix) || pathname !== '/' + prefix + '/' + name || !(name === 'source-model.json' || /^asset-[a-f0-9]{64}\.[a-z0-9]+$/.test(name))) {
    res.writeHead(404); return res.end();
  }
  const file = path.join(archive.replace('{width}', prefix), name);
  if (!fs.existsSync(file)) {res.writeHead(404);return res.end()}
  fs.createReadStream(file).pipe(res);
});
app.listen(0,'127.0.0.1');
await new Promise(r=>app.once('listening',r));
fs.mkdirSync(out,{recursive:true});
const browser = await chromium.launch({executablePath:'/usr/bin/google-chrome', args:['--no-sandbox','--disable-dev-shm-usage']});
try {
 for(const [width,height] of [[390,844],[1440,920]]){
  const ctx=await browser.newContext({viewport:{width,height},colorScheme:'light',deviceScaleFactor:1,reducedMotion:'reduce',locale:'en-US'});
  const oracle=await ctx.newPage();
  const resp=await oracle.goto(url,{waitUntil:'domcontentloaded',timeout:60000});
  if(!resp.ok())throw Error('reference HTTP '+resp.status());
  await oracle.waitForTimeout(2500);
  await oracle.evaluate(()=>document.fonts.ready);
  const refText=await oracle.locator('body').innerText();
  if(!refText.trim()) throw Error('Empty reference '+url);
  await oracle.screenshot({path:path.join(out,'reference-'+width+'.png'),animations:'disabled'});
  const page=await ctx.newPage();
  await page.goto('http://127.0.0.1:'+app.address().port);
  await page.addScriptTag({url:'/bundle.js'});
  if(overlay) await page.addScriptTag({path:overlay});
  const report=await page.evaluate(async({component,width,height,overlay})=>{
    const raw=await fetch('/'+width+'/source-model.json').then(r=>r.json());
    const model=window.dui.decodeModel(raw);
    const screen=model.screens.find(s=>s.id===component || s.route===component || s.route?.path===component);
    const id=screen?.component??component;
    if(!model.components.some(c=>c.id===id)) throw Error('Missing component '+id);
    const opts={width,height,colorScheme:'light',assetUrl:name=>'/'+width+'/'+name};
    if(overlay && window.archiveInputs) Object.assign(opts,window.archiveInputs({model,component:id,opts}));
    const render=window.dui.drawModel(model,id,opts);
    const host=document.querySelector('#host');
    Object.assign(host.style,{width:width+'px',height:height+'px',overflow:'hidden'});
    host.inert=true;
    const style=document.createElement('style');style.textContent=render.fontCss;document.head.append(style);
    const root=host.attachShadow({mode:'open'}); root.innerHTML=render.markup;
    const changes=overlay && window.archiveOverlay?window.archiveOverlay({model,component:id,root,opts}):null;
    await document.fonts.ready;
    return {component:id, modelExtractor:model.extractor, nodeCount:root.querySelectorAll('*').length, text:root.textContent.replace(/^.*\}/s,'').slice(0,300),unresolved:render.unresolved.length,changes};
  },{component,width,height,overlay:!!overlay});
  await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
  report.images=await page.evaluate(async()=>{
    const imgs=[...document.querySelector('#host').shadowRoot.querySelectorAll('img[src]')];
    const visible=imgs.filter(im=>{const r=im.getBoundingClientRect();return r.width>0&&r.height>0&&r.y<innerHeight&&r.bottom>0&&r.x<innerWidth&&r.right>0});
    await Promise.all(visible.map(im=>im.decode().catch(()=>{})));
    return {declared:imgs.length,visible:visible.length,decodedVisible:visible.filter(im=>im.naturalWidth>0).length};
  });
  await page.screenshot({path:path.join(out,'card-'+width+'.png'),animations:'disabled'});
  fs.writeFileSync(path.join(out,'observed-'+width+'.json'),JSON.stringify({width,height,referenceUrl:url,referenceText:refText.trim().slice(0,180),chrome:browser.version(),...report},null,2));
  await ctx.close();
 }
} finally {await browser.close();app.close()}
