// Bind values produced by the public deck's map callback to the existing v1 list item.
import fs from 'node:fs';
import path from 'node:path';
const [input,assets,output]=process.argv.slice(2),model=JSON.parse(fs.readFileSync(input));
const comp=model.components.find(c=>c.id.endsWith('#MobileScreenDeck'));
const walk=(v,f)=>{if(!v||typeof v!=='object')return;f(v);for(const child of Object.values(v))walk(child,f)};
let list,links;
walk(comp.root,n=>{if(n.kind==='list'&&n.source?.path?.[0]==='screens')list=n;if(n.kind==='list'&&n.source?.text==='outgoing')links=n});
if(!list||!links)throw Error('Expected list source missing');
const fields=new Map(Object.entries({
 'isOverlay':'overlay','screenDiff':'screenDiff','screenDiff.kind':'diffKind','cell?.width':'cellWidth','cell.width':'cellWidth',
 'notCaptured > 0 || unverifiedAfterCapture > 0 || unavailable > 0':'hasBadge',
 'notCaptured > 0':'hasNotCaptured','unverifiedAfterCapture > 0':'hasUnverified','unavailable > 0':'hasUnavailable',
 'notCaptured':'notCaptured','unverifiedAfterCapture':'unverifiedAfterCapture','unavailable':'unavailable',
 '!src && sourceModel && screen.component':'hasModelPreview',
 'screen.nativeSource && !cell && !src && !screen.component':'hasNativeSource',
 '!src && !screenDiff && liveRun':'hasLive','src':'image','outgoing.length > 0':'hasOutgoing','outgoing':'outgoing',
 'routeName(screen.path)':'routeName','screen.nativeSource?.name ?? screen.name ?? routeName(screen.path)':'title',
}));
const rewrites={};
walk(list,n=>{
 if(n.kind==='element'&&n.tag==='img'&&n.props?.src?.text==='src') n.props.assetSrc={kind:'item',list:list.id,path:['duiFixture','image']};
 if(n.kind!=='opaque')return;
 const text=n.text.replace(/\s+/g,' ').trim();
 const field=fields.get(text);
 if(!field&&text!=='routeName(target.path)')return;
 if(field)Object.assign(n,{kind:'item',list:list.id,path:['duiFixture',field]});
 else Object.assign(n,{kind:'item',list:links.id,path:['routeName']});
 delete n.text;delete n.reads;
 rewrites[text]=(rewrites[text]??0)+1;
});
fs.mkdirSync(output,{recursive:true});
fs.writeFileSync(path.join(output,'source-model.json'),JSON.stringify(model));
for(const asset of Object.values(JSON.parse(fs.readFileSync(path.join(assets,'thumbnails.json'))))){
 fs.copyFileSync(path.join(assets,asset),path.join(output,asset));
}
fs.writeFileSync(path.join(output,'rewrites.json'),JSON.stringify(rewrites,null,2)+'\n');
