import fs from 'node:fs';
import crypto from 'node:crypto';
import {execFileSync} from 'node:child_process';
import {chromium} from 'playwright-core';
import {transform} from 'lightningcss';
const width=Number(process.argv[2]),height=width===390?844:920;
const browser=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox']});
const results=[];
const paired=process.argv.includes('--paired');
const routes={shadcn:'https://shadcn-admin.netlify.app/403',dui:'https://dui.sh/',demo:'https://dui.sh/demo/',obora:'https://app.obora.me/login'};
try {for(const [name,url] of Object.entries(routes)){
 const page=await browser.newPage({viewport:{width,height},deviceScaleFactor:1,reducedMotion:'reduce',locale:'en-US'});
 try{
  const response=await page.goto(url,{waitUntil:'domcontentloaded',timeout:45000});await page.waitForTimeout(1800);
  await page.evaluate(()=>document.fonts.ready);if(response.status()>=400)throw Error('HTTP '+response.status());
  const identity=await page.evaluate(()=>({title:document.title,length:document.body.innerText.length,url:location.href}));
  if(identity.length<12||/just a moment|access denied|application error/i.test(identity.title))throw Error('unverified content '+JSON.stringify(identity));
  const ref=await page.evaluate(()=>{
    let n=0;for(const el of document.querySelectorAll('*'))el.setAttribute('data-duip',String(++n));
    const boxes={};for(const el of document.body.querySelectorAll('*')){
      const b=el.getBoundingClientRect();if(b.width>0&&b.height>0&&b.right>0&&b.bottom>0&&b.x<innerWidth&&b.y<innerHeight&&getComputedStyle(el).visibility==='visible')boxes[el.dataset.duip]=[b.x,b.y,b.width,b.height];
    }
    return boxes;
  });
  await page.screenshot({path:name+'-reference.png',animations:'disabled'});
  const styles=await page.evaluate(()=>Array.from(document.styleSheets,s=>{try{return Array.from(s.cssRules,r=>r.cssText).join('\n')}catch{return null}}));
  let compiled=0;
  for(let i=0;i<styles.length;i++)if(styles[i])try{
   const css=transform({filename:'page.css',code:Buffer.from(styles[i]),minify:true}).code.toString();
   await page.evaluate(([i,css])=>{const old=document.styleSheets[i],style=document.createElement('style');style.textContent=css;style.media=old.media.mediaText;old.ownerNode.replaceWith(style)},[i,css]);compiled++;
  }catch{}
  const selectors=await page.evaluate(()=>{let out=[];function visit(rs){for(const r of rs){if(r.selectorText)out.push(r.selectorText);if(r.cssRules)visit(r.cssRules)}}for(const s of document.styleSheets)try{visit(s.cssRules)}catch{}return [...new Set(out)]});
  const html=await page.content();
  for(const mode of paired?['stock','fixed']:['fixed']){
  const prefix=paired?name+'-'+mode:name;
  const {matches,unsupported}=JSON.parse(execFileSync(process.env.SELECTOR_BIN||'rust-selectors/target/release/route-selectors',mode==='stock'?['--stock']:[],{input:JSON.stringify({html,selectors}),maxBuffer:64e6}));
  // Intersect style-rule matches with the independent static selector matcher, preserving specificity.
  const guards=await page.evaluate(({matches,unsupported})=>{
    window.restoreParity=[];
    let id=0;const allow=new Set(unsupported);let mismatches=0,rejected=0;
    function visit(rules){for(const r of rules){if(r.selectorText){
      const sel=r.selectorText;if(sel.includes('::')){rejected++;continue}
      const allowed=new Set(matches[sel]||[]);let els;try{els=[...document.querySelectorAll(sel)]}catch{continue}
      if(allow.has(sel)||els.length!==allowed.size||els.some(e=>!allowed.has(e.dataset.duip))){
        mismatches++;const attr='data-parity-allow-'+(++id);
        for(const el of els)if(allowed.has(el.dataset.duip)){el.setAttribute(attr,'');window.restoreParity.push(()=>el.removeAttribute(attr))}
        try{window.restoreParity.push(()=>{r.selectorText=sel});r.selectorText=':is('+sel+'):where(['+attr+'])'}catch{}
      }
    }if(r.cssRules)visit(r.cssRules)}}for(const s of document.styleSheets)try{visit(s.cssRules)}catch{}return {mismatches,pseudoRulesSkipped:rejected}
  },{matches,unsupported});
  await page.screenshot({path:prefix+'-style.png',animations:'disabled'});
  const cdp=await page.context().newCDPSession(page);
  await cdp.send('DOM.enable');await cdp.send('CSS.enable');
  const {root}=await cdp.send('DOM.getDocument');
  const {nodeIds}=await cdp.send('DOM.querySelectorAll',{nodeId:root.nodeId,selector:'h1,h2,p,button,label,a'});
  const faces=new Set();
  for(const nodeId of nodeIds.slice(0,50)){
    const {fonts}=await cdp.send('CSS.getPlatformFontsForNode',{nodeId});for(const f of fonts)if(f.glyphCount)faces.add(f.familyName);
  }
  const probe=await page.evaluate(()=>{
    const canvas=document.createElement('canvas').getContext('2d'),paint=[],fonts=new Set();
    function visit(el){
      const c=getComputedStyle(el);if(c.display==='none'||['STYLE','SCRIPT','LINK','META','NOSCRIPT','TEMPLATE'].includes(el.tagName))return null;
      const id=el.dataset.duip;if(!id)return null;
      const css={};for(const prop of ['display','flex-direction','align-items','justify-content','width','height','min-width','min-height','max-width','max-height','column-gap','row-gap','line-height',...['left','right','top','bottom'].flatMap(d=>['margin-'+d,'padding-'+d,'border-'+d+'-width'])]){
        const val=el.computedStyleMap().get(prop);css[prop]=String(val??c.getPropertyValue(prop));
      }
      const font=[c.fontStyle,c.fontWeight,c.fontSize,c.fontFamily].join(' ');canvas.font=font;
      const text=[...el.childNodes].filter(n=>n.nodeType===3).map(n=>n.textContent).join(' ').replace(/\s+/g,' ').trim();if(text)fonts.add(c.fontFamily);
      if(css['line-height']==='normal')css['line-height']=String(parseFloat(c.fontSize)*1.2)+'px';
      paint.push({id,text,font,color:c.color,bg:c.backgroundColor,line:css['line-height'],radius:c.borderRadius});
      const children=[...el.children].map(visit).filter(Boolean);
      return {id,css,lines:text?[canvas.measureText(text).width]:[],children};
    }
    const tree=visit(document.body);return {tree,paint,fonts:[...fonts]}
  });
  const boxes=JSON.parse(execFileSync('./target/release/app-boxes',{input:JSON.stringify({width,height,tree:probe.tree}),maxBuffer:64e6}));
  const errors=Object.entries(ref).map(([id,b])=>boxes[id]?Math.max(...b.map((v,i)=>Math.abs(v-boxes[id][i]))):null);
  await page.evaluate(({boxes,paint})=>{
    const stage=document.createElement('div');stage.style.cssText='position:fixed;inset:0;background:white;z-index:2147483647;isolation:isolate;overflow:hidden';const sh=stage.attachShadow({mode:'open'});
    for(const p of paint){const b=boxes[p.id];if(!b)continue;const el=document.createElement('div');Object.assign(el.style,{position:'absolute',left:b[0]+'px',top:b[1]+'px',width:b[2]+'px',height:b[3]+'px',background:p.bg,color:p.color,font:p.font,lineHeight:p.line,borderRadius:p.radius,overflow:'hidden'});el.textContent=p.text;sh.append(el)}document.documentElement.append(stage);window.restoreParity.push(()=>stage.remove())
  },{paint:probe.paint,boxes});
  await page.screenshot({path:prefix+'-preview.png'});
  results.push({name,width,mode,hostLists:Object.fromEntries(selectors.filter(s=>s.includes(':host')).map(s=>[s,matches[s]??null])),...identity,sha256:crypto.createHash('sha256').update(styles.filter(Boolean).join('')).digest('hex'),sheets:styles.length,compiled,selectors:selectors.length,unsupported:unsupported.length,...guards,actualFaces:[...faces],fonts:probe.fonts,total:errors.length,within1:errors.filter(e=>e!==null&&e<=1).length,missing:errors.filter(e=>e===null).length,maxError:Math.max(...errors.filter(e=>e!==null))});
  await cdp.detach();
  await page.evaluate(()=>{for(const undo of window.restoreParity.reverse())undo();delete window.restoreParity});
  }
  if(paired)await page.screenshot({path:name+'-compiled-control.png',animations:'disabled'});
 }catch(e){results.push({name,width,error:String(e)})}finally{await page.close()}
}}finally{await browser.close();fs.writeFileSync('web-'+width+'.json',JSON.stringify(results))}
