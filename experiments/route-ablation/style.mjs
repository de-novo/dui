import fs from 'node:fs';import {execFileSync} from 'node:child_process';import {chromium} from 'playwright-core';import {transform} from 'lightningcss';
const browser=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox']});
const props='color background-color font-family font-size font-weight line-height display width height padding-left border-radius position text-align gap margin-top box-shadow border-color visibility'.split(' ');
try{for(const width of [390,1440])for(const [name,url] of Object.entries({shadcn:'https://shadcn-admin.netlify.app/403',obora:'https://app.obora.me/login'})){
 const page=await browser.newPage({viewport:{width,height:width===390?844:920},deviceScaleFactor:1,reducedMotion:'reduce'});await page.goto(url,{waitUntil:'domcontentloaded'});await page.waitForTimeout(1500);await page.evaluate(()=>document.fonts.ready);
 const stem=name+'-'+width;const records={};const warnings=[];
 const snap=async()=>page.evaluate(props=>Object.fromEntries([...document.querySelectorAll('body,body *')].filter(e=>e.dataset.duip).map(e=>[e.dataset.duip,[e.tagName,...props.map(p=>getComputedStyle(e).getPropertyValue(p))]])),props);
 const sheets=await page.evaluate(()=>{let i=0;for(const e of document.querySelectorAll('*'))e.dataset.duip=String(++i);
    const sheets=[...document.styleSheets];window.original=sheets.map(s=>s.ownerNode);return sheets.map(s=>{try{return {href:s.href,css:[...s.cssRules].map(r=>r.cssText).join('\n'),media:s.media.mediaText}}catch{return null}})});
 const ref=await snap();const css=sheets.map(s=>{if(!s)return null;try{return transform({filename:'page.css',code:Buffer.from(s.css),minify:true}).code.toString()}catch(e){warnings.push(String(e));return null}});
 await page.screenshot({path:stem+'-reference.png',animations:'disabled'});
 async function stats(mode){const obs=await snap(),counts={},examples={};
   for(const [id,r] of Object.entries(ref))if(obs[id])for(let j=1;j<r.length;j++)if(r[j]!==obs[id][j]){
    const p=props[j-1];counts[p]=(counts[p]||0)+1;if(!examples[p])examples[p]=[r[0],r[j],obs[id][j]];
   }records[mode]={counts,examples};await page.screenshot({path:stem+'-'+mode+'.png',animations:'disabled'});}
 for(const mode of ['raw','compiled','guard','keepTheme','keepReset','keepBoth','delegated']){
  await page.evaluate(({sheets,css,mode})=>{
    for(const e of document.querySelectorAll('style[data-probe-sheet]'))e.remove();
    for(let i=0;i<sheets.length;i++){const s=sheets[i],orig=window.original[i];if(!s||!orig)continue;
     orig.disabled=false;if(mode==='delegated')continue;
     const text=mode==='raw'?s.css:css[i];if(!text)continue;const el=document.createElement('style');el.dataset.probeSheet='1';el.media=s.media;el.textContent=text;orig.after(el);orig.disabled=true;
    }
  },{sheets,css,mode});
  if(!['raw','compiled'].includes(mode)){
   const sels=await page.evaluate(()=>{const all=[];function visit(rs){for(const r of rs){if(r.selectorText)all.push(r.selectorText);if(r.cssRules)visit(r.cssRules)}}for(const sh of document.styleSheets)if(!sh.disabled)try{visit(sh.cssRules)}catch{}return [...new Set(all)]});
   const m=JSON.parse(execFileSync('rust-selectors/target/release/route-selectors',{input:JSON.stringify({html:await page.content(),selectors:sels}),maxBuffer:64e6}));
   const diff=await page.evaluate(({matches,mode})=>{
    let k=0;const changed=[];function visit(rs){for(const r of rs){const s=r.selectorText;
     if(s&&!s.includes('::')){const a=new Set(matches[s]||[]);let es=[];try{es=[...document.querySelectorAll(s)]}catch{}
      if(es.some(e=>!a.has(e.dataset.duip))||es.length!==a.size){
       changed.push({selector:s,properties:[...r.style],matched:es.length,lost:es.filter(e=>!a.has(e.dataset.duip)).length});
       const theme=/^:root,\s*:host$/.test(s),reset=/^html,\s*:host$/.test(s);
       const preserve=(theme&&['keepTheme','keepBoth'].includes(mode))||(reset&&['keepReset','keepBoth'].includes(mode));
       if(mode!=='delegated'&&!preserve){const attr='data-match-'+(++k);for(const e of es)if(a.has(e.dataset.duip))e.setAttribute(attr,'');try{r.selectorText=':is('+s+'):where(['+attr+'])'}catch{}}
      }}if(r.cssRules)visit(r.cssRules)}}for(const sh of document.styleSheets)if(!sh.disabled)try{visit(sh.cssRules)}catch{}return changed;
   },{matches:m.matches,mode});
   records[mode+'Selectors']=diff;
  }
  await page.evaluate(()=>document.fonts.ready);await stats(mode);
 }
 fs.writeFileSync(stem+'.json',JSON.stringify({records,warnings,sheets:sheets.map((s,i)=>({readable:!!s,compiled:!!css[i]}))}));await page.close();
}}finally{await browser.close()}
