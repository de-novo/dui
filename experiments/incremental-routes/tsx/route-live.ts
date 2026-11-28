// Scratch viewer prototype. The current complete model remains available to newly mounted cards.
import type {Model} from "./modelDocument";
type Store={current:Model,listeners:Map<string,Set<()=>void>>};
const stores=new WeakMap<Model,Store>();
function get(model:Model):Store{
  let s=stores.get(model);
  if(!s){s={current:model,listeners:new Map()};stores.set(model,s)}
  return s;
}
export function currentModel(model:Model|undefined):Model|undefined{
  return model?get(model).current:undefined;
}
export function subscribeCard(model:Model|undefined,component:string|undefined,notify:()=>void):()=>void{
  if(!model||!component)return ()=>{};
  const store=get(model);
  let set=store.listeners.get(component);
  if(!set){set=new Set();store.listeners.set(component,set)}
  set.add(notify);
  return ()=>{set.delete(notify);if(!set.size)store.listeners.delete(component)};
}
export function publishCards(previous:Model, next:Model, ids:string[]):void{
  const store=get(previous);
  store.current=next;stores.set(next,store);
  const dirty=new Set(ids);
  for(const component of new Set((next.screens??[]).filter(s=>dirty.has(s.id)).map(s=>s.component))){
    for(const notify of store.listeners.get(component)??[])notify();
  }
}
