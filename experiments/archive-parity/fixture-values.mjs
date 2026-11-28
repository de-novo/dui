import assets from './thumbnails/thumbnails.json';
import { routeName, captureBadgeCounts } from './demo/src/features/map/CaptureCard.tsx';
// Augment each input record with its source callback's pure derived fields. No DOM access.
const original=window.archiveInputs;
window.archiveInputs=(ctx)=>{
 const payload=original(ctx);
 const archive=payload.slotValues['src/preview.tsx#Viewer.archive'];
 const byId=new Map(archive.screens.map(s=>[s.id,s]));
 const width=Math.max(...archive.screens.flatMap(s=>s.cells.map(c=>c.width)));
 const deck=ctx.model.components.find(c=>c.id.endsWith('#MobileScreenDeck'));
 for(const slot of deck.slots){
  if(slot.name==='width')payload.slotValues[slot.id]=width;
  if(slot.name==='widths')payload.slotValues[slot.id]=[...new Set(archive.screens.flatMap(s=>s.cells.map(c=>c.width)))].sort((a,b)=>b-a);
 }
 for(const screen of archive.screens){
  const cell=screen.cells.find(c=>c.width===width&&c.image)??screen.cells.find(c=>c.image)??screen.cells[0];
  const image=cell?.image?assets[cell.image]:null;
  const counts=captureBadgeCounts(screen.cells);
  const outgoing=archive.links.filter(l=>l.source===screen.id&&l.target!==screen.id).map(l=>byId.get(l.target))
    .filter((v,i,a)=>v&&a.findIndex(x=>x?.id===v.id)===i).slice(0,4).map(t=>({id:t.id,routeName:routeName(t.path)}));
  screen.duiFixture={...counts,cellWidth:cell?.width??null,screenDiff:null,diffKind:null,image,
   overlay:screen.path.includes('#overlay:'),hasNotCaptured:counts.notCaptured>0,
   hasUnverified:counts.unverifiedAfterCapture>0,hasUnavailable:counts.unavailable>0,
   hasBadge:counts.notCaptured+counts.unverifiedAfterCapture+counts.unavailable>0,
   hasModelPreview:false,hasLive:false,hasNativeSource:!!screen.nativeSource&&!cell&&!image&&!screen.component,
   hasOutgoing:outgoing.length>0,outgoing,title:screen.nativeSource?.name??screen.name??routeName(screen.path),routeName:routeName(screen.path)};
 }
 return payload;
};
