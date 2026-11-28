import fs from 'node:fs';
import {chromium} from 'playwright-core';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const browser=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--allow-file-access-from-files']});
const rows=[];
try {
 for(const width of [390,1440]){
  const page=await browser.newPage({viewport:{width,height:width===390?844:920},deviceScaleFactor:1});
  fs.writeFileSync('page.html','<!doctype html><meta charset=utf-8><style>body{font:16px sans-serif;margin:20px}canvas{display:block}</style><h2>Korean word boundaries</h2>');
  await page.goto(pathToFileURL(path.resolve('page.html')).href);
  rows.push(...await page.evaluate(async width=>{
   const face=new FontFace('Probe','url(Korean.ttf)');await face.load();document.fonts.add(face);
   const c=document.createElement('canvas').getContext('2d'),out=[];
   for(const size of [17,24])for(const text of ['한글 글꼴과 화면','한 한','한  한','한\u00a0한','한 한 ','한 A','A 한','A A','서울 2026 Seoul']){
    const span=document.createElement('span');span.style.cssText='font:'+size+'px Probe;white-space:pre;display:inline-block';span.textContent=text;document.body.append(span);
    const dom=span.getBoundingClientRect().width;span.remove();
    for(const kern of ['auto','normal','none'])for(const spacing of [0,1]){
     c.font=size+'px Probe';c.fontKerning=kern;c.wordSpacing=spacing+'px';
     const measure=t=>c.measureText(t).width;
     const pieces=text.split(/([ \u00a0]+)/).filter(Boolean);
     out.push({width,size,text,kern,spacing,dom,whole:measure(text),separate:pieces.reduce((a,s)=>a+measure(s),0),pieces:pieces.map(s=>[s,measure(s)])});
    }
   }
   for(const [label,split] of [['Chrome Canvas: whole run',false],['Chrome Canvas: separate words and spaces',true]]){
    const p=document.createElement('p');p.textContent=label;document.body.append(p);
    const canvas=document.createElement('canvas');canvas.width=width-40;canvas.height=52;document.body.append(canvas);
    const ctx=canvas.getContext('2d');ctx.font='24px Probe';let x=0;
    for(const s of split?['한글',' ','글꼴과',' ','화면']:['한글 글꼴과 화면']){ctx.fillText(s,x,32);x+=ctx.measureText(s).width;}
    ctx.fillStyle='#a32';ctx.fillRect(x,10,1,30);
   }
   return out;
  },width));
  await page.screenshot({path:'boundary-'+width+'.png'});await page.close();
 }
} finally {await browser.close();}
fs.writeFileSync('boundary.json',JSON.stringify(rows));
