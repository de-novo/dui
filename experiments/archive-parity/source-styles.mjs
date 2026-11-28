// Build a research overlay from source locations, JSX class expressions and bundled CSS.
// The browser consumes this sidecar without sampling the reference or its computed styles.
import fs from 'node:fs';
import path from 'node:path';
import {parse} from '@babel/parser';
import postcss from 'postcss';
import selectorParser from 'postcss-selector-parser';

const [site,modelPath,cssPath,out]=process.argv.slice(2);
const model=JSON.parse(fs.readFileSync(modelPath)), programs=new Map(), nodes={};
function visit(v,f){if(!v||typeof v!=='object')return;f(v);for(const c of Object.values(v))visit(c,f)}
function expr(e){
 if(!e)return null;
 if(e.type==='StringLiteral')return {literal:e.value};
 if(e.type==='Identifier')return {name:e.name};
 if(e.type==='ConditionalExpression')return {test:expr(e.test),yes:expr(e.consequent),no:expr(e.alternate)};
 if(e.type==='BinaryExpression' && e.operator==='+')return {concat:[expr(e.left),expr(e.right)]};
 if(e.type==='BinaryExpression' && e.operator==='===' && e.left.type==='Identifier' && e.right.type==='StringLiteral')return {eq:[e.left.name,e.right.value]};
 return null;
}
for(const component of model.components)visit(component.root,node=>{
 if(node.kind!=='element'||!node.location)return;
 const file=node.location.file;
 if(!programs.has(file)){
  const ast=parse(fs.readFileSync(path.join(site,file),'utf8'),{sourceType:'module',plugins:['typescript','jsx']});
  const classes=new Map();
  visit(ast.program,v=>{
   if(v.type!=='JSXOpeningElement')return;
   const cls=v.attributes.find(a=>a.name?.name==='className');
   if(cls)classes.set(v.loc.start.line+':'+(v.loc.start.column+1),expr(cls.value?.expression??cls.value));
  });
  programs.set(file,classes);
 }
 const cls=programs.get(file).get(node.location.line+':'+node.location.column);
 const preserve=(node.style??[]).filter(s=>s.from?.syntax==='inline').map(s=>s.property);
 if(cls||node.style?.length)nodes[node.id]={cls,preserve};
});
const css=postcss.parse(fs.readFileSync(cssPath,'utf8'));
css.walkRules(rule=>{
 rule.selector=selectorParser(sel=>{
  sel.walkPseudos(s=>{if(s.value===':root')s.value=':host'});
  sel.walkTags(s=>{
   if(s.value==='html')s.replaceWith(selectorParser.pseudo({value:':host'}));
   if(s.value==='body')s.replaceWith(selectorParser.className({value:'dui-document-body'}));
  });
 }).processSync(rule.selector);
});
// The application stylesheet and static class literals originate in source; preserve inline styles.
function apply({root,opts},records,css){
 const context={showMobileDeck:opts.width<=768,isMobile:opts.width<=768,collapsed:opts.width<=600,mobileView:'deck',showOverview:true,showDetails:false,staticDemo:true};
 function val(x){
  if(!x)return undefined;
  if('literal'in x)return x.literal;
  if('name'in x)return context[x.name];
  if('eq'in x)return Object.hasOwn(context,x.eq[0])?context[x.eq[0]]===x.eq[1]:undefined;
  if('test'in x){const t=val(x.test);return t===undefined?undefined:val(t?x.yes:x.no)}
  if('concat'in x){const [l,r]=x.concat.map(val);return l===undefined?undefined:l+(r??'')}
 }
 const style=document.createElement('style');style.textContent=css;root.prepend(style);
 let classes=0, resolved=0;
 for(const el of root.querySelectorAll('[data-model-node]')){
  const record=records[el.dataset.modelNode];if(!record)continue;
  const name=val(record.cls);if(typeof name==='string'){el.className=name;classes++}
  const keep=new Set(record.preserve.map(s=>s.replace(/[A-Z]/g,x=>'-'+x.toLowerCase())));
  for(const key of Array.from(el.style))if(!keep.has(key))el.style.removeProperty(key);
  resolved++;
 }
 return {classes,styleNodes:resolved};
}
fs.writeFileSync(out,'window.archiveOverlay=(ctx)=>('+apply.toString()+')(ctx,'+JSON.stringify(nodes)+','+JSON.stringify(css.toString())+');');
