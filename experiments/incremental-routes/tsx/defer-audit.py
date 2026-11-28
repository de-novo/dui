"""Replay the patch stream through the pinned production reader, then independently remap each edit."""
import sys
from pathlib import Path
p=Path(sys.argv[1]);s=p.read_text()
s=s.replace("async function verify(wire){",'''const {applyModelPatch}=await import('./checkout/apps/canvas/src/features/model/hotReload.ts');
function canonical(m){
 // The production patch reader materializes empty entity arrays and sorts IDs
 // with localeCompare; the schema writer omits empty arrays and uses byte order.
 const copy=JSON.parse(JSON.stringify(m));
 for(const k of ['files','screens','components','tokens','edges','itemSchemas']){
   if(Array.isArray(copy[k])){
     const key=k==='files'?'path':'id';
     copy[k].sort((a,b)=>a[key]<b[key]?-1:a[key]>b[key]?1:0);
     if(k!=='files'&&!copy[k].length)delete copy[k];
   }
 }
 if(Array.isArray(copy.diagnostics)&&!copy.diagnostics.length)delete copy.diagnostics;
 return copy;
}
async function serverSnapshot(wire){''').replace(' if(snapshot.revision!==wire.revision)throw Error("revision changed before audit");',''' if(snapshot.revision!==wire.revision)throw Error("snapshot revision mismatch");
 return canonical(snapshot.model);
}
async function verify(live){''')
s=s.replace('const fresh=JSON.parse(fs.readFileSync(path.join(archive,\'source-model.json\'),\'utf8\'));','const fresh=canonical(JSON.parse(fs.readFileSync(path.join(archive,\'source-model.json\'),\'utf8\')));')
s=s.replace('isDeepStrictEqual(snapshot.model,fresh)','isDeepStrictEqual(live,fresh)').replace('diffPaths(snapshot.model,fresh)','diffPaths(live,fresh)').replace('project(snapshot.model,root)','project(live,root)')
s=s.replace('routeMode:doc.patch?.routeRenderMode','delta:doc.patch,routeMode:doc.patch?.routeRenderMode')
s=s.replace('  freshPrior=model;const samples=[];', '''  freshPrior=model;const samples=[], edits=[];
  const startingWire=await page.evaluate(()=>{const {url,revision}=window.__wire.at(-1);return {url,revision}});
  const startingModel=await serverSnapshot(startingWire);
  let lastRevision=startingWire.revision;
''')
s=s.replace("window.__wire.filter(x=>x.kind==='patch').at(-1)??null","(()=>{const w=window.__wire.filter(x=>x.kind==='patch').at(-1);if(!w)return null; const {delta,...metadata}=w;return metadata})()")
s=s.replace('   const audit=wire&&result.visible?await verify(wire):null;','''   const audit=null;
   if(result.visible&&wire?.revision!==lastRevision+1)throw Error("noncontiguous patch sequence");
   if(wire)lastRevision=wire.revision;
   edits.push({source:next,wire});
''')
s=s.replace("  await page.close();\n  fs.writeFileSync(file,original);",'''  const patches=await page.evaluate(()=>window.__wire.filter(w=>w.kind==="patch").map(w=>[w.revision,w.delta]));
  const deltas=new Map(patches);
  const endingModel=await serverSnapshot(edits.at(-1).wire);
  await page.close();
  // Stop monitoring during audit replays: use a separate copy for each fresh map.
  const auditDir=path.join(dest,'audit-fixture');
  fs.cpSync(cfg.project,auditDir,{recursive:true,filter:src=>!src.split(path.sep).some(k=>k==='.git'||k==='node_modules')});
  const savedProject=cfg.project;cfg.project=auditDir;
  let live=startingModel;
  for(const [j,edit] of edits.entries()){
    if(!samples[j].visible)continue;
    const delta=deltas.get(edit.wire.revision);if(!delta)throw Error("missing measured wire patch");
    live=canonical(applyModelPatch(live,delta));
    fs.writeFileSync(path.join(auditDir,cfg.file),edit.source);
    samples[j].audit=await verify(live);
  }
  cfg.project=savedProject;
  const streamExact=isDeepStrictEqual(live,endingModel);if(!streamExact)throw Error("replayed final model differs from live snapshot");
  fs.rmSync(auditDir,{recursive:true});
  fs.writeFileSync(path.join(dest,'result.json'),JSON.stringify({label:cfg.label,sourceFile:cfg.file,screen,modelSha256:crypto.createHash('sha256').update(modelBuf).digest('hex'),modelBytes:modelBuf.length,chrome:browser.version(),streamExact,rows},null,2));
  fs.writeFileSync(file,original);''')
p.write_text(s)
