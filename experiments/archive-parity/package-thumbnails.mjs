// Only copy PNG assets explicitly named by the demo's anonymous archive dataset.
import fs from 'node:fs/promises';
import crypto from 'node:crypto';
import path from 'node:path';
const [graphFile,runsFile,out]=process.argv.slice(2);
const graph=JSON.parse(await fs.readFile(graphFile)),runs=JSON.parse(await fs.readFile(runsFile));
const files=[...new Set([...(graph.overview??[]),...(graph.cells??[])].map(c=>c.image).filter(Boolean))];
await fs.mkdir(out,{recursive:true});
const assets={},unavailable={};
for(const file of files){
 if(!/^[a-zA-Z0-9_-]{1,180}\.png$/.test(file)) throw Error('Unexpected asset name');
 const url=new URL('/demo/archive/'+encodeURIComponent(runs[0].key)+'/'+encodeURIComponent(file),'https://dui.sh');
 const r=await fetch(url,{redirect:'error'});
 if(!r.ok){unavailable[file]=r.status;continue;}
 const bytes=Buffer.from(await r.arrayBuffer());
 if(bytes.length>5000000||bytes.subarray(0,8).toString('hex')!=='89504e470d0a1a0a')throw Error('Invalid image');
 const name='asset-'+crypto.createHash('sha256').update(bytes).digest('hex')+'.png';
 await fs.writeFile(path.join(out,name),bytes);
 assets[file]=name;
}
await fs.writeFile(path.join(out,'unavailable.json'),JSON.stringify(unavailable,null,2)+'\n');
await fs.writeFile(path.join(out,'thumbnails.json'),JSON.stringify(assets,null,2)+'\n');
