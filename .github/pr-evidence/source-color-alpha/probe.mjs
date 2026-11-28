import { chromium } from "playwright-core";
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const [binary, output] = process.argv.slice(2);
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "source-color-alpha-"));
const project = path.join(scratch, "app");
const palette = path.join(project, "node_modules", "lab-palette");
fs.mkdirSync(palette, {recursive:true});
fs.mkdirSync(output, {recursive:true});
fs.writeFileSync(path.join(palette,"package.json"), JSON.stringify({exports:{".":{style:"./colors.css"}}}));
fs.writeFileSync(path.join(palette,"colors.css"), "@theme { --color-ice: #e8f0ff; }");
fs.writeFileSync(path.join(project,"theme.css"), '@import "tailwindcss"; @import "lab-palette"; .unrelated { background-color: #fff; }');
const app=path.join(project,"Progress.tsx");
const source=`import "./theme.css";
export default function Progress() {
  return <main style={{ backgroundColor:"#203040", color:"#ffffff", padding:24 }}>
    <h1>Catalog progress</h1><section aria-busy="true" data-phase="waiting">
       <p>Checking one batch</p>
       <div className="bg-ice/8" style={{ width:128, height:16 }} />
       <div className="bg-ice/20" style={{ width:160, height:16 }} />
       <div className="bg-ice/35" style={{ width:96, height:16 }} />
    </section>
  </main>;
}`;
fs.writeFileSync(app,source);
const env={...process.env,HOME:scratch};
const report=JSON.parse(execFileSync(binary,["map",project,"--entry","Progress.tsx"],{env,encoding:"utf8"}));
const model=JSON.parse(fs.readFileSync(path.join(report.output,"source-model.json")));
const screen=model.screens.find(s=>s.component.endsWith("#Progress"));
if(!screen) throw Error("Progress screen missing");
const server=spawn(binary,["serve",report.output],{env,stdio:["ignore","pipe","pipe"]});
const origin=await new Promise((resolve,reject)=>{const timeout=setTimeout(()=>reject(Error("serve timeout")),10000);server.stdout.on("data",b=>{const url=String(b).match(/http:\/\/127\.0\.0\.1:\d+/);if(url){clearTimeout(timeout);resolve(url[0]);}})});
const browser=await chromium.launch({executablePath:process.env.CHROME_PATH??"/usr/bin/google-chrome"});
const rows=[];
try{
for(const [name,width,height] of [["desktop",1440,920],["mobile",390,844]]){
  fs.writeFileSync(app, source);
  const c=await browser.newContext({viewport:{width,height},recordVideo:{dir:output,size:{width,height}}});
  const p=await c.newPage();
  const url=new URL(origin);for(const [k,v] of Object.entries({view:"overview",screen:screen.id,width,height}))url.searchParams.set(k,v);
  await p.goto(url.href,{waitUntil:"domcontentloaded"});
  const target=p.locator(name==="desktop"?'.react-flow__node[data-id="'+screen.id+'"]':'article[data-screen-id="'+screen.id+'"]').locator(".approximate-model-content");
  await target.waitFor();
  const progress=target.locator('[data-phase="waiting"]');
  await progress.getByText("Checking one batch").waitFor();
  const colors=await progress.locator("div").evaluateAll(nodes=>nodes.map(n=>getComputedStyle(n).backgroundColor));
  if(colors.length!==3||colors.some(c=>c==="rgba(0, 0, 0, 0)"))throw Error("missing bar colors: "+JSON.stringify(colors));
  await p.screenshot({path:path.join(output,name+".png")});
  if(process.env.FULL_CARD_SHOTS==="1")await target.screenshot({path:path.join(output,name+"-card.png")});
  await p.waitForTimeout(350);
  const start=performance.now();fs.writeFileSync(app,source.replace("Checking one batch","Checking next batch"));
  await progress.getByText("Checking next batch").waitFor({timeout:5000});
  await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
  rows.push({width,height,colors,visibleEditMs:Math.round(performance.now()-start)});
  await p.waitForTimeout(400);const video=p.video();await c.close();await video.saveAs(path.join(output,name+".webm"));
}
fs.writeFileSync(path.join(output,"fixture.json"),JSON.stringify(rows,null,2));
}finally{await browser.close();server.kill("SIGTERM");}
