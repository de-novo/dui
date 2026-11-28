import fs from 'node:fs';
import {chromium} from 'playwright-core';
const browser=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox']});
try{for(const width of [390,1440]){
 const page=await browser.newPage({viewport:{width,height:width===390?844:920},deviceScaleFactor:1,reducedMotion:'reduce'});
 await page.goto('https://dui.sh/',{waitUntil:'networkidle'});await page.evaluate(()=>document.fonts.ready);
 const serialize=await page.evaluate(()=>{
  function project(node){
   if(node.nodeType===3)return node.textContent;
   if(node.nodeType!==1||['SCRIPT','NOSCRIPT','TEMPLATE'].includes(node.tagName))return null;
   return {ns:node.namespaceURI,tag:node.localName,attrs:[...node.attributes].filter(a=>!a.name.startsWith('on')).map(a=>[a.namespaceURI,a.name,a.value]),children:[...node.childNodes].map(project).filter(n=>n!==null)};
  }
  let index=0;const boxes={};
  for(const el of document.body.querySelectorAll('*')){el.dataset.studyId=++index;const r=el.getBoundingClientRect();if(r.width&&r.height&&r.x<innerWidth&&r.right>0&&r.y<innerHeight&&r.bottom>0)boxes[index]=[r.x,r.y,r.width,r.height]}
  return {tree:project(document.body),boxes};
 });
 await page.screenshot({path:'flow-ref-'+width+'.png',animations:'disabled'});
 const score=await page.evaluate(async ({tree,boxes})=>{
  const build=n=>{if(typeof n==='string')return document.createTextNode(n);const el=document.createElementNS(n.ns,n.tag);for(const [ns,k,v] of n.attrs)el.setAttributeNS(ns,k,v);for(const c of n.children)el.append(build(c));return el};
  document.body.replaceWith(build(tree));await Promise.all([...document.images].map(im=>im.decode().catch(()=>{})));await document.fonts.ready;
  let passed=0;for(const [id,b] of Object.entries(boxes)){const r=document.querySelector('[data-study-id="'+id+'"]').getBoundingClientRect();if(Math.max(...[r.x,r.y,r.width,r.height].map((v,i)=>Math.abs(v-b[i])))<=1)passed++;}
  return {passed,total:Object.keys(boxes).length};
 },serialize);
 await page.screenshot({path:'flow-out-'+width+'.png',animations:'disabled'});fs.writeFileSync('flow-'+width+'.json',JSON.stringify(score));await page.close();
}}finally{await browser.close()}
