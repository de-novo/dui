"""Add outside-timer correctness checks and per-save execution counters to the measured harness."""
import sys
from pathlib import Path
base,out=map(Path,sys.argv[1:])
s=base.read_text()
s=s.replace("import {chromium}","import {isDeepStrictEqual} from 'node:util';\nimport {chromium}")
s=s.replace("const rows=[];",'''const rows=[];
let freshPrior=model;
function project(m,root){
 const index=new Map((m.components??[]).map(c=>[c.id,c])), seen=new Set();
 function walk(x){if(!x||typeof x!=='object')return;if(x.kind==='instance'&&typeof x.component==='string')visit(x.component);for(const v of Object.values(x))walk(v)}
 function visit(id){if(seen.has(id))return;seen.add(id);walk(index.get(id)?.root)}
 visit(root);return [...seen].sort().map(id=>index.get(id));
}
function diffPaths(a,b,p='',out=[]){
 if(isDeepStrictEqual(a,b)||out.length>=8)return out;
 if(!a||!b||typeof a!=='object'||typeof b!=='object'){out.push(p);return out}
 for(const k of new Set([...Object.keys(a),...Object.keys(b)]))diffPaths(a[k],b[k],p+'/'+k,out);
 return out;
}
async function verify(wire){
 const u=new URL(wire.url);
 for(const k of ['wait','revision','statusRevision'])u.searchParams.delete(k);
 const snapshot=await (await fetch(u)).json();
 if(snapshot.revision!==wire.revision)throw Error("revision changed before audit");
 const archive=JSON.parse(execFileSync(cfg.binary,['map',cfg.project,...(cfg.mapArgs??[])],{env:{...env,DUI_HOT_TIMING:''},encoding:'utf8',stdio:['ignore','pipe','pipe'],maxBuffer:512*1024*1024})).output;
 const fresh=JSON.parse(fs.readFileSync(path.join(archive,'source-model.json'),'utf8'));
 const root=fresh.screens.find(s=>s.id===screen).component, index=new Map(freshPrior.components.map(c=>[c.id,c]));
 const changed=new Set(fresh.components.filter(c=>!isDeepStrictEqual(index.get(c.id),c)).map(c=>c.id));
 const impacted=fresh.screens.filter(s=>project(fresh,s.component).some(c=>changed.has(c.id))).map(s=>s.id).sort();
 freshPrior=fresh;
 const exact=isDeepStrictEqual(snapshot.model,fresh);
 return {exact,routeExact:isDeepStrictEqual(project(snapshot.model,root),project(fresh,root)),mismatches:exact?[]:diffPaths(snapshot.model,fresh),expectedScreens:impacted,changedComponents:[...changed].sort()};
}
''')
s=s.replace("const native=Response.prototype.json;window.__wire=[];","const native=Response.prototype.json;window.__wire=[];window.__duiRendered=[];")
s=s.replace("parseMs:parsed-start,parseEnd:","url:this.url,routeMode:doc.patch?.routeRenderMode,fallback:doc.patch?.routeFallback,affectedScreens:doc.patch?.affectedScreens,affectedComponents:doc.patch?.affectedComponents,parseMs:parsed-start,parseEnd:")
s=s.replace("window.__result=null;let done", "window.__duiRendered=[];window.__result=null;let done")
s=s.replace("   samples.push({i:i+1", """   const renders=await page.evaluate(()=>window.__duiRendered??[]);
   const audit=wire&&result.visible?await verify(wire):null;
   samples.push({audit,routeMode:wire?.routeMode,fallback:wire?.fallback,affectedScreens:wire?.affectedScreens,affectedComponents:wire?.affectedComponents,renderCalls:renders.length,renderedRoots:[...new Set(renders)].sort(),i:i+1""")
s=s.replace('  const samples=[];','  freshPrior=model;const samples=[];')
out.write_text(s)
