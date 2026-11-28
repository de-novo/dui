import fs from 'node:fs';
import {chromium} from 'playwright-core';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
fs.writeFileSync('font-page.html','<!doctype html><meta charset=utf-8>');
const browser=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--allow-file-access-from-files']});
try {
 const page=await browser.newPage({deviceScaleFactor:1});
 await page.goto(pathToFileURL(path.resolve('font-page.html')).href);
 for(const [i,task] of JSON.parse(fs.readFileSync('cases.json')).entries()){
  await page.setViewportSize({width:task.width,height:task.width===390?844:920});
  const result=await page.evaluate(async t=>{
   const face=new FontFace('case'+t.family,'url('+t.family+'.ttf)');
   await face.load();document.fonts.add(face);
   const c=document.createElement('canvas');c.width=t.width;c.height=80;
   const ctx=c.getContext('2d');ctx.fillStyle='white';ctx.fillRect(0,0,c.width,c.height);
   ctx.fillStyle='black';ctx.font=t.size+'px case'+t.family;ctx.direction=t.dir;ctx.textAlign='left';ctx.textBaseline='alphabetic';
   ctx.fillText(t.text,12,54);return {width:ctx.measureText(t.text).width,prefixes:Array.from(t.text,(_,j)=>ctx.measureText(t.text.slice(0,j+1)).width),png:c.toDataURL().split(',')[1]};
  },task);
  fs.writeFileSync('ref-'+i+'.png',Buffer.from(result.png,'base64'));fs.writeFileSync('ref-'+i+'.txt',JSON.stringify(result.prefixes));
 }
} finally {await browser.close();}
