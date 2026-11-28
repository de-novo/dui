import {readFile, writeFile} from 'node:fs/promises';
import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright-core';
import {paintProjection} from './paint.mjs';

const [route,widthText,priorCapture] = process.argv.slice(2);
const dir = 'app-transfer/'+route+'-'+widthText;
const json = async file=>JSON.parse(await readFile(dir+'/'+file+'.json','utf8'));
const input=await json('input');
const model=await json('model');
const widths=await json('option-widths');
const heights=await json('normal-heights');
const oracle=await json('oracle');
const fontCss=await readFile(dir+'/font.css','utf8');
// Reuse the pinned baseline painter verbatim without maintaining a second copy.
const source=await readFile(priorCapture,'utf8');
const marker='await projection.evaluate(';
const start=source.indexOf(marker), end=source.indexOf(',{model,boxes,site});',start);
if(start<0||end<0)throw Error('Baseline painter source changed');
const prior=(await import('data:text/javascript;base64,'+Buffer.from('export default '+source.slice(start+marker.length,end)).toString('base64'))).default;
const original=JSON.stringify(model);
if(createHash('sha256').update(original).digest('hex')!==input.sha256)throw Error('input hash mismatch');
const browser=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox']});
const results={};
try {
  const modes=[['prior',prior],['final',paintProjection]];
  for(const [mode,painter] of modes){
    const current=JSON.parse(original);
    let resized=0, resolvedNormal=0;
    function controls(node){
      // New home-source-layout model normalizes auto-sized selects at extraction.
      if(mode==='final'&&Object.hasOwn(heights,node.id)){node.css['line-height']=heights[node.id]+'px';resolvedNormal++}
      if(mode==='final'&&node.tag==='select'&&node.css.width==='auto'&&Object.hasOwn(widths,node.id)){
        const px=k=>parseFloat(node.css[k])||0;
        node.css.width=Math.ceil(widths[node.id]+px('padding-left')+px('padding-right')+px('border-left-width')+px('border-right-width')+(node.css.appearance==='none'?0:20))+'px';resized++;
      }
      node.children.forEach(controls);
    }
    controls(current.tree);
    const boxes=JSON.parse(execFileSync('./target/release/home-layout',{input:JSON.stringify(current),maxBuffer:64e6}));
    const context=await browser.newContext({viewport:{width:input.width,height:input.height},deviceScaleFactor:1,locale:'en-US',reducedMotion:'reduce'});
    const page=await context.newPage();
    const document=new URL('/__dui_projection__',input.url).href;
    await page.route(document,r=>r.fulfill({contentType:'text/html',body:'<!doctype html><html><head></head><body></body></html>'}));
    await page.goto(document);
    if(fontCss)await page.addStyleTag({content:fontCss});
    await page.evaluate(painter,{model:current,boxes,site:input.url});
    await page.screenshot({path:dir+'/'+mode+'.png',animations:'disabled'});
    await context.close();
    const errors=Object.entries(oracle).flatMap(([key,ref])=>boxes[key]?[Math.max(...ref.map((n,i)=>Math.abs(n-boxes[key][i])))]:[]);
    results[mode]={visible:Object.keys(oracle).length,measured:errors.length,within1:errors.filter(x=>x<=1).length,maxError:Math.max(0,...errors),adjustedSelects:resized,normalLineHeights:resolvedNormal};
  }
  await writeFile(dir+'/result.json',JSON.stringify({...input,results},null,2));
} finally {await browser.close()}
