// Bundle in scratch with the pinned public feed plus the viewer's own decode and locale code.
// The URL is /demo/ with no search query, saved state, or authenticated data.
import runs from './runs.json';
import graph from './graph.json';
import { decodeOverview } from './demo/src/data/overview.ts';
import { parseSelection } from './demo/src/model/selection.ts';
import { MESSAGES } from './demo/src/i18n/messages.ts';

const archive=decodeOverview(graph),run=runs[0],selection=parseSelection('',archive);
window.archiveInputs=({model,opts})=>{
  const mobile=opts.width<=768;
  const common={t:MESSAGES.en,locale:'en',staticDemo:true,archive,run,runs,selection,
    initialArchive:archive,visibleArchive:archive,search:'',isDiffView:false,diffBefore:'',diffAfter:'',
    showDetails:false,showOverview:true,showMobileDeck:mobile,mobileView:'deck',isMobile:mobile,
    showTopBar:runs.length>1,showAuditPill:false,collapsed:opts.width<=600,theme:'system',initialRuns:runs};
  const slotValues={};
  for(const c of model.components) for(const s of c.slots??[]){
    if(Object.hasOwn(common,s.name) && (s.kind!=='prop'||c.id.endsWith('#Viewer'))) slotValues[s.id]=common[s.name];
  }
  return {slotValues};
};
