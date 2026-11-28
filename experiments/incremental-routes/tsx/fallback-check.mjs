// Non-timed negative control: a changed class is outside the bounded literal grammar.
import {spawn,execFileSync} from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import {isDeepStrictEqual} from "node:util";
const base=process.cwd(),binary=path.join(base,"checkout/target/release/dui"),project=path.join(base,"projects/admin");
const env={...process.env,DUI_ROUTE_MODE:"shard",DUI_HOT_TIMING:"1",DUI_CHROMIUM:"/missing",HOME:path.join(base,"home-admin")};
const map=()=>JSON.parse(execFileSync(binary,["map",project,"--entry","src/main.tsx"],{env,encoding:"utf8",stdio:["ignore","pipe","pipe"]})).output;
const archive=map(), server=spawn(binary,["serve",archive],{env,stdio:["ignore","pipe","ignore"]});
const file=path.join(project,"src/features/errors/forbidden.tsx"),source=fs.readFileSync(file,"utf8");
try{
 const url=await new Promise((ok,no)=>{const timer=setTimeout(()=>no(Error("no viewer URL")),10000);server.stdout.on("data",s=>{const match=String(s).match(/http:\/\/127\.0\.0\.1:\d+/);if(match){clearTimeout(timer);ok(match[0])}})});
 const runs=await(await fetch(url+"/archive/runs.json")).json();
 const endpoint=new URL("/api/source-model",url);endpoint.searchParams.set("run",runs[0].key);
 let response;
 for(let i=0;i<200;i++){response=await(await fetch(endpoint)).json();if(response.watch?.status==="ready")break;await new Promise(r=>setTimeout(r,20))}
 if(response.watch?.status!=="ready")throw Error("watch not ready");
 const prev=response.revision;
 const edit=source.replace("h-svh","h-screen");if(edit===source)throw Error("fixture changed");
 fs.writeFileSync(file,edit);
 const since=new URL(endpoint);since.searchParams.set("revision",String(prev));since.searchParams.set("wait","1");
 let patch;
 for(let i=0;i<5;i++){const r=await(await fetch(since)).json();if(r.revision>prev){patch=r.patch;break}}
 const current=(await(await fetch(endpoint)).json()).model;
 const fresh=JSON.parse(fs.readFileSync(path.join(map(),"source-model.json")));
 const result={edit:"className h-svh → h-screen",mode:patch?.routeRenderMode,reason:patch?.routeFallback,exact:isDeepStrictEqual(current,fresh)};
 fs.writeFileSync("artifacts/fallback.json",JSON.stringify(result,null,2));
 if(!result.exact||result.mode!=="full")throw Error(JSON.stringify(result));
}finally{fs.writeFileSync(file,source);server.kill()}
