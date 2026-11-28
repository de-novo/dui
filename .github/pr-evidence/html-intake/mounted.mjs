import fs from 'node:fs';
import {spawn} from 'node:child_process';
import puppeteer from 'puppeteer-core';

const root = '/home/user/html-validation';
const file = root + '/current/index.html';
const original = fs.readFileSync(file,'utf8');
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
  await page.$eval(selector,node=>node.dispatchEvent(new MouseEvent('click',{bubbles:true})));
  await page.waitForSelector(selector+'.selected-screen');
  await new Promise(r=>setTimeout(r,500));
  // Pan the selected heading to the center of the available canvas.
  await page.$eval(selector,node=>{
   const host=node.querySelector('.approximate-model-content');
   const heading=host.shadowRoot.querySelector('h1');
   const viewport=node.closest('.react-flow__viewport');
   const pane=viewport.parentElement.getBoundingClientRect();
   const rect=heading.getBoundingClientRect();
   const matrix=new DOMMatrix(getComputedStyle(viewport).transform);
   const x=pane.x+pane.width*.5, y=pane.y+pane.height*.22;
   matrix.e+=x-(rect.x+rect.width*.5);matrix.f+=y-(rect.y+rect.height*.5);
   viewport.style.transform=matrix.toString();
  });
  const rec=await page.screencast({path:root+'/evidence/'+name+'-mounted.webm'});
  const samples=[];
  for(let i=0;i<10;i++){
   const marker=name+' save '+(i+1);
   fs.writeFileSync(file,original.replace(/(<h1[^>]*>)[^<]+/, '$1'+marker));
   const start=performance.now();
   try{
    await page.waitForFunction((sel,text)=>{
     const host=document.querySelector(sel+'.selected-screen .approximate-model-content');
     const h=host?.shadowRoot?.querySelector('h1');
     if(h?.innerText.trim()!==text)return false;
     const range=document.createRange();range.selectNodeContents(h);
     const r=range.getBoundingClientRect(), x=r.x+r.width/2,y=r.y+r.height/2;
     return r.width>0 && document.elementFromPoint(x,y)===host.parentElement;
    },{timeout:2500,polling:'raf'},selector,marker);
    await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
    samples.push(Math.round(performance.now()-start));
   }catch{samples.push(null)}
   await new Promise(r=>setTimeout(r,200));
  }
  await page.screenshot({path:root+'/evidence/'+name+'-mounted.png'});
  await rec.stop();
  const sorted=samples.filter(x=>x!==null).sort((a,b)=>a-b);
  results[name]={width,height,samples,misses:10-sorted.length,median:sorted.length?(sorted[Math.floor((sorted.length-1)/2)]+sorted[Math.floor(sorted.length/2)])/2:null,p95:sorted[Math.ceil(sorted.length*.95)-1]??null};
  console.log(results[name]);
  await page.close();
 }
 fs.writeFileSync(root+'/evidence/mounted.json',JSON.stringify(results,null,2));
} finally {fs.writeFileSync(file,original);await browser.close();server.kill()}
