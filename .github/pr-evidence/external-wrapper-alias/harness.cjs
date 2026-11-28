const {chromium}=require('/home/user/paper456-bench/node_modules/playwright-core');
const fs=require('node:fs'),path=require('node:path'),{execFileSync,spawn}=require('node:child_process'),assert=require('node:assert/strict');
const root='/home/user/dui490',bin=root+'/dui',out=root+'/evidence';
fs.mkdirSync(out,{recursive:true});
const pageBody=`import {Banner,Plain} from './barrel';
declare function useStatus():string;
export default function App(){
 const status=useStatus();
 return <main><h1>Station inventory</h1><Banner><h2>Incoming freight</h2><p>{status}</p></Banner><Plain><p>Local control</p></Plain></main>
}`;
(async()=>{const result={};const br=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--disable-dev-shm-usage']});
try {for(const mode of ['bare','supplied']){
 const dir=root+'/'+mode,src=dir+'/src';fs.mkdirSync(src,{recursive:true});
 fs.writeFileSync(src+'/App.tsx',pageBody);fs.writeFileSync(src+'/barrel.ts',"export {Callout as Banner, Plain} from './wrappers'");
 fs.writeFileSync(src+'/wrappers.tsx',"import * as Widgets from 'sample-components'; const Frame=Widgets.Root; export const Callout=Frame; export function Plain({children}){return <section>{children}</section>}");
 if(mode==='supplied')fs.writeFileSync(dir+'/dui.json',JSON.stringify({sourceInputs:{defaultState:'test',states:{test:{slots:{'src/App.tsx#App.status':'Unloaded at dock 3'}}}}}));
 const map=JSON.parse(execFileSync(bin,['map',dir,...(mode==='supplied'?['--entry','src/App.tsx']:[])],{encoding:'utf8',env:{...process.env,DUI_CHROMIUM:'/absent'}}));
 const model=JSON.parse(fs.readFileSync(map.output+'/source-model.json'));
 const server=spawn(bin,['serve',map.output,'--port','19844'],{stdio:['ignore','ignore','pipe']});
 const contexts=[];
 try {
 const url='http://127.0.0.1:19844';
 let runs;for(let i=0;i<100;i++){try{runs=await(await fetch(url+'/archive/runs.json')).json();break;}catch{await new Promise(r=>setTimeout(r,100));}}
 const cardRows=[];
 for(const [width,height] of [[1440,920],[390,844]]){
 const ctx=await br.newContext({viewport:{width,height},deviceScaleFactor:1,recordVideo:mode==='bare'?{dir:out+'/clips',size:{width,height}}:undefined});contexts.push(ctx);
 const page=await ctx.newPage();await page.goto(url+'/?view=overview&run='+runs[0].key+'&width='+width+'&height='+height);
 const host=page.locator('.approximate-model-content').filter({has:page.getByText('Station inventory',{exact:true})}).first();
 await host.locator('h2').waitFor({timeout:15000});await host.scrollIntoViewIfNeeded();
 const facts=await host.evaluate(h=>{const root=h.shadowRoot;const external=root.querySelector('[data-model-module]');return {module:external?.dataset.modelModule,heading:external?.querySelector('h2')?.innerText,slot:external?.querySelector('p')?.innerText,local:root.querySelector('section p')?.innerText};});
 assert.equal(facts.heading,'Incoming freight');assert.equal(facts.module,'sample-components Root');assert.equal(facts.local,'Local control');assert.equal(facts.slot==='Unloaded at dock 3',mode==='supplied');
 await page.keyboard.press('Shift'); await host.evaluate(h=>h.parentElement.requestFullscreen()); await page.waitForTimeout(500);
 await page.screenshot({path:out+'/'+mode+'-'+width+'.png'});cardRows.push({width,height,ctx,page,host,facts,samples:[]});
 }
 for(let i=1;i<=10;i++){const marker='Incoming freight '+i;fs.writeFileSync(src+'/App.tsx',pageBody.replace('Incoming freight',marker));const t=performance.now();await Promise.all(cardRows.map(async r=>{try{await r.host.getByText(marker,{exact:true}).waitFor({timeout:6000});await r.page.evaluate(()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done))));r.samples.push(+(performance.now()-t).toFixed(1));}catch{r.samples.push(null);}}));}
 result[mode]={command:mode==='bare'?'dui map PROJECT':'dui map PROJECT --entry src/App.tsx',screenCount:model.screens.length,sourceInputs:fs.existsSync(map.output+'/source-inputs.json'),defaultMapBrowser:map.browser??null,rows:[]};
 for(const r of cardRows){result[mode].rows.push({width:r.width,height:r.height,...r.facts,savesMs:r.samples});const video=r.page.video();await r.ctx.close();if(video)fs.renameSync(await video.path(),out+'/bare-'+r.width+'.webm');}
 }finally{for(const ctx of contexts)await ctx.close().catch(()=>{});server.kill();fs.writeFileSync(src+'/App.tsx',pageBody);await new Promise(r=>server.exitCode!==null?r():server.once('exit',r));}
 }}finally{fs.writeFileSync(out+'/results.json',JSON.stringify(result,null,2)+'\n');await br.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
