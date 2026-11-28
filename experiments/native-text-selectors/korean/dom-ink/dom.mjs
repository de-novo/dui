import fs from 'node:fs';
import path from 'node:path';
import {pathToFileURL} from 'node:url';
import {chromium} from 'playwright-core';
const width=Number(process.argv[2]);
const texts=['한글 글꼴과 화면','서울 2026 Seoul','화면 설정 변경','오늘은 12월','가나다라마바사','글자 간격 확인'];
const browser=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--allow-file-access-from-files']});
try {
 const page=await browser.newPage({viewport:{width,height:width===390?844:920},deviceScaleFactor:1});
 fs.writeFileSync('probe.html','<!doctype html><meta charset=utf-8><style>body{margin:0;background:white;color:black}section{height:60px;padding-left:12px;line-height:48px;white-space:pre}i{display:inline-block;width:0;height:0;vertical-align:baseline}</style>');
 await page.goto(pathToFileURL(path.resolve('probe.html')).href);
 const rows=await page.evaluate(async texts=>{
  const f=new FontFace('Probe','url(Korean.ttf)');await f.load();document.fonts.add(f);const rows=[];
  for(const size of [17,24])for(const text of texts){
   const s=document.createElement('section');s.style.fontFamily='Probe';s.style.fontSize=size+'px';const mark=document.createElement('i');s.append(mark,document.createTextNode(text));document.body.append(s);
   const b=mark.getBoundingClientRect(),top=s.getBoundingClientRect().top;
   rows.push({text,size,x:b.left,y:b.top-top,top});
  }return rows;
 },texts);
 await page.screenshot({path:'original.png'});fs.writeFileSync('rows.json',JSON.stringify(rows));
}finally{await browser.close();}
