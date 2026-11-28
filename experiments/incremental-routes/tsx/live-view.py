from pathlib import Path
import shutil,sys
root=Path(sys.argv[1]);d=root/'apps/canvas/src/features/model'
shutil.copy(Path(__file__).with_name('route-live.ts'),d/'route-live.ts')
p=d/'useSourceModelHotReload.ts';s=p.read_text()
s='import {publishCards} from "./route-live";\n'+s
a='          let changed = false;';s=s.replace(a,a+'\n          const precedingModel=model;')
a='          if (changed && !stopped) setState({ archive, model });'
assert s.count(a)==1
s=s.replace(a,'''          if (changed && !stopped) {
            const direct=new URLSearchParams(location.search).get("routeLive")==="1";
            if(direct && raw.kind==="patch" && raw.patch?.routeRenderMode==="shard" && raw.patch?.stableGraph && !raw.graphPatch)
              publishCards(precedingModel,model,raw.patch.affectedScreens??[]);
            else setState({archive,model});
          }''')
p.write_text(s)
p=d/'ApproximateModelFrame.tsx';s=p.read_text();s='import {useCallback,useSyncExternalStore} from "react";\nimport {currentModel,subscribeCard} from "./route-live";\n'+s
a='  const routeKey=model && componentId ? routeRenderKey(model,componentId) : model;'
assert a in s
s=s.replace(a,'''  const listen=useCallback((notify:()=>void)=>subscribeCard(model,componentId,notify),[model,componentId]);
  const token=useCallback(()=>{
    const current=currentModel(model);
    return current && componentId ? routeRenderKey(current,componentId) : current;
  },[model,componentId]);
  const routeKey=useSyncExternalStore(listen,token,token);
  const latest=currentModel(model);''').replace('if (!renderer || !model || !componentId)','if (!renderer || !latest || !componentId)').replace('return renderer.render(model, componentId, {','return renderer.render(latest, componentId, {')
p.write_text(s)
