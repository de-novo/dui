"""Apply to a disposable pinned product checkout. Activation follows each watcher response."""
from pathlib import Path
import sys

base=Path(sys.argv[1])/'apps/canvas/src/features/model'
p=base/'hotReload.ts';s=p.read_text();start=s.index('export function applyModelPatch(');i=s.index('  return {',start);s=s[:i]+s[i:].replace('  return {','  const next = {',1).replace('  } as Model;\n}', '''  } as Model;
  const experiment=patch as SourceModelPatch & {routeRenderMode?:string};
  if (experiment.routeRenderMode==="shard") {
    const roots=new Map<string,object>();
    const dirty=new Set(patch.affectedScreens??[]);
    for(const screen of next.screens??[]) {
      if(dirty.has(screen.id)) roots.set(screen.component,next);
      else if(!roots.has(screen.component)) roots.set(screen.component,routeRenderKey(model,screen.component));
    }
    routeKeys.set(next,roots);
  }
  return next;
}''',1)
s+='''\n// Stable view inputs remain covered by the hook's other dependencies.
const routeKeys=new WeakMap<Model,Map<string,object>>();
export function routeRenderKey(model: Model, root: string): object {
  return routeKeys.get(model)?.get(root)??model;
}
'''
s=s.replace('if(dirty.has(screen.id)) roots.set(screen.component,next);','if(dirty.has(screen.id)) roots.set(screen.component,{});').replace('return routeKeys.get(model)?.get(root)??model;','''let keys=routeKeys.get(model);
  if(!keys){keys=new Map();routeKeys.set(model,keys)}
  let token=keys.get(root);
  if(!token){token={};keys.set(root,token)}
  return token;''')
p.write_text(s)
p=base/'ApproximateModelFrame.tsx';s=p.read_text().replace('const modelFontStyles','import { routeRenderKey } from "./hotReload";\n\nconst modelFontStyles',1).replace('  const colorScheme = useViewerColorScheme();','  const colorScheme = useViewerColorScheme();\n  const routeKey=model && componentId ? routeRenderKey(model,componentId) : model;').replace('      return renderer.render(model, componentId, {','''      const counters=(globalThis as typeof globalThis & {__duiRendered?:string[]}).__duiRendered;
      counters?.push(componentId);
      return renderer.render(model, componentId, {''').replace('[renderer, model, componentId, width, height, colorScheme, assetUrl, input]','[renderer, routeKey, componentId, width, height, colorScheme, assetUrl, input]')
p.write_text(s)
