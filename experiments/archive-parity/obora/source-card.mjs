// Offline replay of public, declarative HTML facts plus the archived compiled sheet.
import fs from 'node:fs';
import path from 'node:path';
import {chromium} from 'playwright-core';
const [archive, input, out] = process.argv.slice(2);
const model = JSON.parse(fs.readFileSync(path.join(archive,'source-model.json')));
const tree = model.components.find(c => c.id === model.screens[0].component).root;
const browser = await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox']});
try {
 for (const [width,height] of [[390,844],[1440,920]]) {
  const page = await browser.newPage({viewport:{width,height},locale:'en-US',colorScheme:'light',reducedMotion:'reduce'});
  await page.route('**/*',async route=>{
   const url = new URL(route.request().url());
   if(url.origin !== 'https://archive.invalid') return route.abort();
   if(url.pathname === '/static') return route.fulfill({contentType:'text/html; charset=utf-8',path:path.join(input,'index.html')});
   if(url.pathname === '/') return route.fulfill({contentType:'text/html; charset=utf-8',body:'<!doctype html><html lang="ko"><meta charset="utf-8"><link rel="stylesheet" href="/style.css"><body></body></html>'});
   const name=url.pathname.slice(1);
   if(!/^(style\.css|[\w.-]+\.woff2)$/.test(name)) return route.abort();
   await route.fulfill({path:path.join(input,name)});
  });
  await page.goto('https://archive.invalid/');
  await page.evaluate(root=>{
   function mount(node,parent){
    if(node.kind==='text'){parent.append(document.createTextNode(node.parts.filter(p=>p.kind==='literal').map(p=>p.value).join('')));return;}
    const tag=node.tag;
    if(!['body','main','form','p','svg','circle','path','button','span','div','label','input','select','option','a','h1','h2','section'].includes(tag)) throw Error('Unexpected tag '+tag);
    const el=tag==='body'?document.body:['svg','path','circle'].includes(tag)?document.createElementNS('http://www.w3.org/2000/svg',tag):document.createElement(tag);
    for(const [key,expr] of Object.entries(node.props||{})){
     if(expr.kind==='literal' && /^(class|id|type|placeholder|for|disabled|required|selected|name|role|autofocus|spellcheck|aria-[\w-]+|autocomplete|viewbox|d|fill|stroke|stroke-width|cx|cy|r)$/.test(key)) el.setAttribute(key==='viewbox'?'viewBox':key,expr.value);
    }
    if(tag!=='body') parent.append(el);
    for(const child of node.children||[]) mount(child,el);
   }
   mount(root,document.documentElement);
  },tree);
  await page.evaluate(async()=>{await document.fonts.ready;await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))});
  await page.screenshot({animations:'disabled',path:path.join(out,'source-'+width+'.png')});
  await page.goto('https://archive.invalid/static');
  await page.evaluate(async()=>{await document.fonts.ready;await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))});
  await page.screenshot({animations:'disabled',path:path.join(out,'static-'+width+'.png')});
  await page.close();
 }
} finally {await browser.close()}
