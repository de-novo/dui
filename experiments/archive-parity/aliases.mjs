// Recover local calls rejected when a public prop and its destructured binding have different names.
import fs from 'node:fs';
import path from 'node:path';
import {parse} from '@babel/parser';
const [project,input,folder]=process.argv.slice(2);
const model=JSON.parse(fs.readFileSync(input)), repairs=[];
const trees=new Map();
function visit(value,cb) {
 if(!value||typeof value!=='object')return;
 cb(value);
 for(const child of Object.values(value))visit(child,cb);
}
function tree(file) {
 if(!trees.has(file)){
  const source=fs.readFileSync(path.join(project,file),'utf8');
  const ast=parse(source,{sourceType:'module',plugins:['typescript','jsx']});
  const calls=new Map(),functions=new Map();
  visit(ast.program,n=>{
    if(n.type==='JSXElement')calls.set(n.loc.start.line+':'+(n.loc.start.column+1),n);
    if(n.type==='FunctionDeclaration' && n.id)functions.set(n.id.name,n);
  });
  trees.set(file,{source,calls,functions});
 }
 return trees.get(file);
}
for(const owner of model.components){
 visit(owner.root,n=>{
  if(n.kind!=='placeholder'||n.reason!=='Unsupported component prop')return;
  const file=n.location.file,src=tree(file);
  const call=src.calls.get(n.location.line+':'+n.location.column)?.openingElement;
  const targetName=call?.name.name;
  const target=model.components.find(c=>c.id===file+'#'+targetName);
  const params=src.functions.get(targetName)?.params[0];
  if(!call||!target||params?.type!=='ObjectPattern')return;
  const aliases=new Map();
  for(const p of params.properties)if(p.type==='ObjectProperty' && p.key.type==='Identifier' && p.value.type==='Identifier'){
   aliases.set(p.key.name,p.value.name);
  }
  if(![...aliases].some(([pub,local])=>pub!==local))return;
  const props={};
  for(const a of call.attributes){
   const local=aliases.get(a.name?.name);
   if(!local||!target.slots.some(s=>s.name===local && s.kind==='prop'))return;
   const expr=a.value?.expression;
   if(expr?.type==='Identifier'){
    const slot=owner.slots.find(s=>s.name===expr.name);
    if(!slot)return;
    props[local]={kind:'slot',slot:slot.id};
   }else if(expr?.type==='ArrowFunctionExpression'){
    props[local]={kind:'opaque',text:src.source.slice(expr.start,expr.end)};
   }else return;
  }
  if(call.selfClosing!==true)return;
  repairs.push({file,line:n.location.line,component:target.id,aliases:[...aliases].filter(([a,b])=>a!==b)});
  delete n.reason;Object.assign(n,{kind:'instance',component:target.id,props});
 });
}
fs.mkdirSync(folder,{recursive:true});
fs.writeFileSync(path.join(folder,'source-model.json'),JSON.stringify(model));
fs.writeFileSync(path.join(folder,'repairs.json'),JSON.stringify(repairs,null,2)+'\n');
