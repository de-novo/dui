// Research adapter for literal class selectors and author layer blocks.
import postcss from 'postcss';
import {compile} from '../../platform-style-rules/registry.mjs';

const registry=compile();
const properties = new Map([
  ['grid-template-columns',['display:grid','tracks']],
  ['grid-column',['display:grid','spans']],
  ['object-fit',['img','fit']],
  ['margin-left',['css-length','value']],
]);
const paint=new Set(['color','background-color','padding-top','padding-bottom','padding-inline-start','padding-inline-end']);
function outranks(a,b) {
  if(!b)return true;
  if(a.important!==b.important)return a.important;
  if(a.layer!==b.layer)return a.important?a.layer<b.layer:a.layer>b.layer;
  return a.order>b.order;
}

export function buildPlan(model,css,assetMap={},onLoss) {
  const sheet=postcss.parse(css);
  const layers=new Map(),decls=[],diagnostics=[];
  let order=0;
  function scan(parent,layer=Infinity){
    for(const item of parent.nodes||[]){
      if(item.type==='comment')continue;
      if(item.type==='atrule' && item.name==='layer'){
        const names=item.params.split(',').map(x=>x.trim());
        for(const name of names)if(!layers.has(name))layers.set(name,layers.size);
        if(item.nodes && names.length===1 && layer===Infinity)scan(item,layers.get(names[0]));
        else if(item.nodes){
          diagnostics.push('unsupported nested layer');
          onLoss?.({code:'unsupported-layer', expression:item.params}, item.source.start);
        }
      } else if(item.type==='rule' && /^\.[\w-]+$/.test(item.selector)){
        for(const d of item.nodes||[])if(d.type==='decl')decls.push({className:item.selector.slice(1),property:d.prop,value:d.value,important:!!d.important,layer,order:order++,line:d.source.start.line,column:d.source.start.column});
      } else {
        const expression=item.selector??item.name;
        diagnostics.push('unsupported selector or condition: '+expression);
        onLoss?.({code:'unsupported-selector-or-condition', expression:item.selector??('@'+item.name+' '+item.params).trim()}, item.source.start);
      }
    }
  }
  scan(sheet);
  const nodes=[];
  function visit(node,parent,index){
    if(!node)return;
    const classes=new Set((node.unresolvedStyle||[]).filter(x=>x.syntax==='class').flatMap(x=>x.text.split(/\s+/)));
    const eligible=decls.filter(x=>classes.has(x.className));
    const winners=new Map();
    for(const d of eligible)if(outranks(d,winners.get(d.property)))winners.set(d.property,d);
    const facts=[], unmapped=[];
    for(const d of winners.values()){
      let mapping=properties.get(d.property);
      if(!mapping && paint.has(d.property))mapping=['cascade','declarations'];
      if(!mapping){
        if(onLoss)unmapped.push(d);
        continue;
      }
      const [operation,field]=mapping;
      const file=(node.style||[]).map(x=>x.from?.location?.file).find(x=>x?.endsWith('.css'));
      const fact=registry.extract({platform:'web',operation,location:{file:file??'<stylesheet>',line:d.line,column:d.column},values:{[field]:{property:d.property,value:d.value,important:d.important}}});
      facts.push({...fact,draw:registry.lower(fact,'web').operation});
    }
    if(facts.length){
      const image=node.tag==='img'?{src:assetMap[node.props?.src?.value],alt:node.props?.alt?.value??'',style:Object.fromEntries([...winners].filter(([p])=>['width','height','background-color'].includes(p)).map(([p,d])=>[p,d.value]))}:null;
      nodes.push({id:node.id,parent,index,facts,image});
    }
    for(const d of unmapped){
      const retained=facts.length>0 && node.tag==='img' && ['width','height'].includes(d.property);
      const code=retained?'platform-specific-declaration':'unsupported-declaration';
      onLoss({code,nodeId:node.id,property:d.property,value:d.value,important:d.important},d);
    }
    (node.children||[]).forEach((c,i)=>visit(c,node.id,i));
  }
  for(const component of model.components)visit(component.root,null,0);
  return {nodes,diagnostics};
}

export function replay(root,plan){
  const lookup=id=>root.querySelector('[data-model-node="'+CSS.escape(id)+'"]');
  for(const n of plan.nodes){
    let el=lookup(n.id);
    if(!el && n.image){
      const mark=lookup(n.parent)?.childNodes[n.index];
      if(mark?.textContent!=='[img]' || !/^data:image\/png;base64,/.test(n.image.src??''))continue;
      el=root.createElement('img');el.src=n.image.src;el.alt=n.image.alt;el.dataset.modelNode=n.id;
      for(const [p,v] of Object.entries(n.image.style))el.style.setProperty(p,v);
      mark.replaceWith(el);
    }
    if(el)for(const fact of n.facts)for(const d of Object.values(fact.fields))el.style.setProperty(d.property,d.value,d.important?'important':'');
  }
}
