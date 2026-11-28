import {mkdir, writeFile} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright-core';

const routes = {shadcn:'https://shadcn-admin.netlify.app/403',demo:'https://dui.sh/demo/',obora:'https://app.obora.me/login'};
const [route,widthText] = process.argv.slice(2);
const width = Number(widthText), height = width === 390 ? 844 : 920;
const dir = 'app-transfer/'+route+'-'+width;
await mkdir(dir,{recursive:true});
const browser = await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox']});
try {
  const page = await browser.newPage({viewport:{width,height},deviceScaleFactor:1,locale:'en-US',reducedMotion:'reduce'});
  const sheets=new Map(), pending=[];
  page.on('response', response=>{
    if(response.request().resourceType()==='stylesheet'&&response.ok())pending.push(response.text().then(body=>sheets.set(response.url(),body)).catch(()=>{}));
  });
  const url=routes[route];
  const response=await page.goto(url,{waitUntil:'domcontentloaded',timeout:45000});
  if(!response.ok() || new URL(page.url()).origin !== new URL(url).origin)throw Error('Unexpected response/redirect: '+response.status());
  await page.waitForTimeout(2000);
  await page.evaluate(()=>document.fonts.ready);
  await Promise.all(pending);
  const snapshot=await page.evaluate(responses=>{
    if(!document.body || document.body.innerText.trim().length<12 || /just a moment|access denied|application error/i.test(document.title))throw Error('Unverified route');
    const ctx=document.createElement('canvas').getContext('2d');
    const sides=['left','right','top','bottom'];
    const layout=['display','width','height','min-width','min-height','max-width','max-height','flex-direction','flex-wrap','flex-grow','flex-shrink','flex-basis','align-items','justify-content','order','column-gap','row-gap','grid-template-columns','overflow-x','overflow-y','box-sizing',...sides.flatMap(s=>['margin-'+s,'padding-'+s,'border-'+s+'-width'])];
    const paint=['background','background-color','background-image','background-size','background-position','border',...sides.map(s=>'border-'+s),'border-radius','box-shadow','color','font-family','font-size','font-weight','font-style','line-height','letter-spacing','text-align','text-transform','white-space','object-fit','opacity','color-scheme','text-overflow','appearance','cursor','border-color','z-index','backdrop-filter','overflow','scrollbar-width','text-decoration'];
    const inherit=['color','font-family','font-size','font-weight','font-style','line-height','letter-spacing','text-align','text-transform','white-space'];
    const widths={}, normalHeights={};
    let imageCount=0, shadowHosts=0, textNodes=0, elements=0, unstyledSheets=0;
    const fontRules=[];
    function fontFaces(rules,base){for(const rule of rules){
      if(rule.type===CSSRule.FONT_FACE_RULE){
        const absolute=rule.cssText.replace(/url\((['"]?)(.*?)\1\)/g,(_,q,path)=>'url('+JSON.stringify(new URL(path,base).href)+')');
        fontRules.push(absolute);
      }else if(rule.cssRules)fontFaces(rule.cssRules,base);
    }}
    for(const sheet of document.styleSheets){try{fontFaces(sheet.cssRules,sheet.href??location.href)}catch{
      const css=responses[sheet.href];if(!css){unstyledSheets++;continue}
      const readable=new CSSStyleSheet();readable.replaceSync(css);fontFaces(readable.cssRules,sheet.href);
    }}
    function visit(el,id){
      const cs=getComputedStyle(el), css={}, typed=el.computedStyleMap(), tag=el.localName;
      if(cs.display==='none'||['style','script','link','template','noscript','meta','option','title','defs'].includes(tag))return null;
      for(const key of layout) css[key]=String(typed.get(key)??cs.getPropertyValue(key));
      for(const key of paint)css[key]=cs.getPropertyValue(key);
      const normal=css['line-height']==='normal';
      if(normal)css['line-height']=parseFloat(css['font-size'])*1.2+'px';
      const font=cs.fontStyle+' '+cs.fontWeight+' '+cs.fontSize+' '+cs.fontFamily;
      function measure(text){
        ctx.font=font;ctx.letterSpacing=cs.letterSpacing==='normal'?'0px':cs.letterSpacing;return ctx.measureText(text).width;
      }
      if(normal){
        ctx.font=font;const m=ctx.measureText('Hg');
        normalHeights[id]=m.fontBoundingBoxAscent+m.fontBoundingBoxDescent;
      }
      const attrs={};const node={id,tag,attrs,css,children:[],text:'',lines:[]};elements++;
      if(el.shadowRoot)shadowHosts++;
      if(tag==='img'){
        attrs.src=el.currentSrc||el.src;
        if(el.naturalWidth)node.intrinsic={width:el.naturalWidth,height:el.naturalHeight};
        imageCount++;
      }
      function addText(raw,key){
        const text=raw.replace(/\s+/g,' ').trim();if(!text)return;
        if(normal)normalHeights[key]=normalHeights[id];
        const style=Object.fromEntries(inherit.map(k=>[k,css[k]]));style.display='inline';
        node.children.push({id:key,tag:'#text',attrs:{},css:style,text,lines:[measure(text)],words:text.match(/\S+\s*/g).map(measure),children:[]});textNodes++;
      }
      if(tag==='select'){
        node.options=Array.from(el.options,o=>({text:o.text,selected:o.selected}));
        widths[id]=Math.max(0,...node.options.map(o=>measure(o.text)));
        addText(el.selectedOptions[0]?.text??'',id+'/selected');
      } else {
        let e=0,i=0;
        for(const child of el.childNodes){
          if(child.nodeType===Node.ELEMENT_NODE){const desc=visit(child,id+'/'+e++);if(desc)node.children.push(desc)}
          if(child.nodeType===Node.TEXT_NODE)addText(child.textContent,id+'/t'+i);
          i++;
        }
      }
      return node;
    }
    const tree=visit(document.body,'body');
    return {tree,widths,normalHeights,fontRules,counts:{elements,textNodes,imageCount,shadowHosts,fontRules:fontRules.length,unreadableStylesheets:unstyledSheets},title:document.title};
  },Object.fromEntries(sheets));
  // Rectangles are recorded separately and are never read by either adapter or painter.
  const oracle=await page.evaluate(()=>{
    const boxes={};
    function scan(el,id){
      const r=el.getBoundingClientRect(),c=getComputedStyle(el);
      if(r.width>0&&r.height>0&&r.right>0&&r.bottom>0&&r.x<innerWidth&&r.y<innerHeight&&c.visibility==='visible')boxes[id]=[r.x,r.y,r.width,r.height];
      Array.from(el.children).forEach((child,i)=>scan(child,id+'/'+i));
    }
    scan(document.body,'body');return boxes;
  });
  await page.screenshot({path:dir+'/reference.png',animations:'disabled'});
  const model=JSON.stringify({width,height,tree:snapshot.tree});
  await writeFile(dir+'/model.json',model);
  await writeFile(dir+'/oracle.json',JSON.stringify(oracle));
  await writeFile(dir+'/font.css',snapshot.fontRules.join('\n'));
  await writeFile(dir+'/input.json',JSON.stringify({route,url,width,height,title:snapshot.title,counts:snapshot.counts,sha256:createHash('sha256').update(model).digest('hex'),chrome:browser.version()}));
  await writeFile(dir+'/normal-heights.json',JSON.stringify(snapshot.normalHeights));
  await writeFile(dir+'/option-widths.json',JSON.stringify(snapshot.widths));
} finally {await browser.close()}
