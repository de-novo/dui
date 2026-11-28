import fs from 'node:fs';
import {transform} from 'lightningcss';
import {parseDocument} from 'htmlparser2';
import {selectAll} from 'css-select';
import {calculate} from 'specificity';
const html='<main class="theme"><section><i class="tag"></i><b id="probe" class="tag hot" data-state="on"></b></section></main>';
const doc=parseDocument(html);
const selectors=['b','.hot','#probe','.theme .tag','section > b','i + b','i ~ b','[data-state="on"]',':is(.hot,#absent)',':where(#probe)',':not(.cold)','section:has(i) > b','.theme > b',':nth-child(2 of .tag)'];
const cases=[];
for(const sel of selectors)for(const reverse of [false,true])for(const important of [false,true])for(const layers of [false,true]){
 const declarations=[{s:'.hot',hex:'#123456',important:false,layer:'base'},{s:sel,hex:'#bc4520',important,layer:'override'}];
 if(reverse)declarations.reverse();
 const rule=d=>d.s+'{color:'+d.hex+(d.important?'!important':'')+'}';
 const style=(layers?'@layer base,override;':'')+declarations.map(d=>layers?'@layer '+d.layer+'{'+rule(d)+'}':rule(d)).join('');
 const compile=css=>transform({filename:'fixture.css',code:Buffer.from(css),minify:true}).code.toString();
 const compiled=compile(style);
 let candidates=[],error=null;
 for(const [order,d] of declarations.entries()){
  try{
    const selector=compile(rule(d)).split('{')[0];
    const matches=selectAll(selector,doc).some(el=>el.attribs.id==='probe');
    if(matches){let {A,B,C}=calculate(selector);candidates.push({...d,order,specificity:A*10000+B*100+C})}
  }catch(e){error=e.message;}
 }
 function color(withLayers){
   if(error)return null;
   const rank=d=>[Number(d.important),withLayers&&layers?(d.layer==='override'?1:0)*(d.important?-1:1):0,d.specificity,d.order];
   const winner=[...candidates].sort((a,b)=>{let x=rank(a),y=rank(b);for(let i=0;i<x.length;i++)if(x[i]!==y[i])return y[i]-x[i];return 0})[0];
   return winner?.hex??'#000000';
 }
 cases.push({sel,reverse,important,layers,style,compiled,error,ordinary:color(false),layerAware:color(true)});
}
fs.writeFileSync('candidates.json',JSON.stringify({html,cases}));
