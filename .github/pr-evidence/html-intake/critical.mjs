import {PNG} from 'pngjs';
import pixelmatch from 'pixelmatch';
import fs from 'node:fs';
import {spawn} from 'node:child_process';
import puppeteer from 'puppeteer-core';

const root = '/home/user/html-validation';
const file = root + '/current/index.html';

const archive = JSON.parse(fs.readFileSync(root+'/evidence/summary.json')).current.archive;
const server = spawn('/home/user/dui-html/target/debug/dui',['open',archive,'--no-open'],{env:{...process.env,HOME:root+'/home-current'}});
const url = await new Promise(resolve => server.stdout.on('data',chunk=>{
  const match=String(chunk).match(/http:\/\/127\.0\.0\.1:\d+/);
  if(match) resolve(match[0]);
}));
const browser=await puppeteer.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--disable-dev-shm-usage']});
const selector='[data-id="route:/"]';
const results={};
try {
 for(const [name,width,height] of [['desktop',1440,920],['mobile',390,844]]) {
  const page=await browser.newPage();
  await page.setViewport({width,height});
  await page.goto(url+'/?width='+width+'&height='+height);
  if(name==='mobile'){
   await page.waitForSelector('.mobile-view-tab');
   await page.evaluate(()=>[...document.querySelectorAll('.mobile-view-tab')].find(b=>b.textContent.includes('Map')).click());
  }
  await page.waitForSelector(selector+' .approximate-model-content');
  const reference=await browser.newPage();
  await reference.setJavaScriptEnabled(false);
  const collect=root=>{
   const text=node=>node.textContent.replace(/\s+/g,' ').trim();
   return {headings:[...root.querySelectorAll('h1,h2')].map(text),
    tables:[...root.querySelectorAll('table')].map(table=>[...table.rows].map(row=>[...row.cells].map(text)))};
  };
  for(const [slug,route] of [['index','/'],['cli','/cli.html'],['architecture','/architecture.html'],['examples','/examples.html'],['overlay','/examples.html#overlay:manifest-dialog']]){
   const overlay=slug==='overlay';
   await reference.goto('file://'+root+'/current/'+(overlay?'examples.html':slug+'.html'));
   if(!overlay)await reference.evaluate(()=>document.querySelectorAll('dialog:not([open])').forEach(d=>d.remove()));
   const expected=await reference.evaluate((fn,overlay)=>eval('('+fn+')')(overlay?document.querySelector('dialog'):document),collect.toString(),overlay);
   const id='[data-id="route:'+route+'"] .approximate-model-content';
   const actual=await page.$eval(id,(host,fn)=>eval('('+fn+')')(host.shadowRoot),collect.toString());
   const png=part=>PNG.sync.read(fs.readFileSync(root+'/evidence/'+name+'-'+slug+'-'+part+'.png'));
   const ref=png('reference'), card=png('card');
   if(ref.width!==card.width||ref.height!==card.height)throw Error('pixel dimensions differ');
   const mismatch=pixelmatch(ref.data,card.data,null,ref.width,ref.height,{threshold:.12});
   results[name+':'+slug]={expected,actual,missingHeadings:expected.headings.filter(x=>!actual.headings.includes(x)),tablesEqual:JSON.stringify(expected.tables)===JSON.stringify(actual.tables),matchingPixelFraction:1-mismatch/(ref.width*ref.height)};
  }
  await page.close();await reference.close();
 }
 fs.writeFileSync(root+'/evidence/critical.json',JSON.stringify(results,null,2));
} finally {await browser.close();server.kill()}
