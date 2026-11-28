import {spawn} from 'node:child_process';import puppeteer from 'puppeteer-core';import path from 'node:path';
const [archive,home,outdir]=process.argv.slice(2);const server=spawn('/home/user/dui-html/target/debug/dui',['open',archive,'--no-open'],{env:{...process.env,HOME:home},stdio:['ignore','pipe','pipe']});let out='';const url=await new Promise((res,rej)=>{server.stdout.on('data',c=>{out+=c;const m=out.match(/http:\/\/127\.0\.0\.1:\d+/);if(m)res(m[0])});setTimeout(()=>rej(Error(out)),5000)});
const sleep=(ms)=>new Promise(r=>setTimeout(r,ms));
async function force(page,id,xoff){await page.evaluate((id,xoff)=>{const node=document.querySelector(`[data-id="${CSS.escape(id)}"]`);const viewport=document.querySelector('.react-flow__viewport');if(!node||!viewport)return;const nums=[...node.style.transform.matchAll(/-?\d+(?:\.\d+)?/g)].map(m=>Number(m[0]));viewport.style.transform=`translate(${xoff-(nums[0]??0)}px, ${24-(nums[1]??0)}px) scale(1)`},id,xoff);await sleep(500)}
for(const d of [{n:'desktop',w:1440,h:920,bw:1620,bh:1000},{n:'mobile',w:390,h:844,bw:900,bh:980}]){
 const browser=await puppeteer.launch({executablePath:'/usr/bin/google-chrome',headless:true,args:['--no-sandbox','--disable-dev-shm-usage'],protocolTimeout:60000});
 const page=await browser.newPage();await page.setViewport({width:d.bw,height:d.bh,deviceScaleFactor:1});await page.goto(`${url}/?width=${d.w}&height=${d.h}`,{waitUntil:'domcontentloaded'});await page.waitForSelector('.react-flow__node .approximate-model-content',{timeout:15000});await sleep(500);
 const video=path.join(outdir,`${d.n}-behavior.webm`);const rec=await page.screencast({path:video});
 await force(page,'route:/',205);await force(page,'route:/examples.html',205);await force(page,'route:/examples.html#overlay:manifest-dialog',205);await force(page,'route:/architecture.html',205);
 await rec.stop();await browser.close();console.log(video);
}
server.kill();
