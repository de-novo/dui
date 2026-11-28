// Executed inside the preceding real-route driver with the same reference and Taffy boxes.
  const file=tag=>'home-'+width+'-'+tag+'.png';
  fs.copyFileSync('dui-reference.png',file('reference'));
  fs.copyFileSync('dui-preview.png',file('taffy'));
  await page.evaluate(()=>document.documentElement.lastElementChild.remove());
  const controls={};
  for(const mode of ['assets','clip','assets-clip']){
    controls[mode]=await page.evaluate(({boxes,paint,mode})=>{
      const original=new Map([...document.querySelectorAll('[data-duip]')].map(e=>[e.dataset.duip,e]));
      const stage=document.createElement('div');stage.id='experiment-stage';stage.style.cssText='position:fixed;inset:0;background:white;z-index:2147483647;isolation:isolate;overflow:hidden';
      const sh=stage.attachShadow({mode:'open'});let assets=0,clipped=0;
      for(const p of paint){
        const b=boxes[p.id],src=original.get(p.id);if(!b||!src)continue;
        const graphic=mode.includes('assets')&&src.matches('img,svg');
        if(mode.includes('assets')&&src.parentElement?.closest('svg'))continue;
        const el=graphic?src.cloneNode(true):document.createElement('div');
        if(graphic){assets++;if(src.tagName==='IMG')el.src=src.currentSrc||src.src;}
        Object.assign(el.style,{position:'absolute',left:b[0]+'px',top:b[1]+'px',width:b[2]+'px',height:b[3]+'px',margin:'0',background:p.bg,color:p.color,font:p.font,lineHeight:p.line,borderRadius:p.radius,overflow:'hidden'});
        if(!graphic)el.textContent=p.text;
        if(mode.includes('clip')){
          let l=0,t=0,r=b[2],bot=b[3];
          for(let a=src.parentElement;a&&a!==document.body;a=a.parentElement){
            const ab=boxes[a.dataset.duip];if(!ab)continue;const c=getComputedStyle(a);
            if(c.overflowX!=='visible'){l=Math.max(l,ab[0]-b[0]);r=Math.min(r,ab[0]+ab[2]-b[0]);}
            if(c.overflowY!=='visible'){t=Math.max(t,ab[1]-b[1]);bot=Math.min(bot,ab[1]+ab[3]-b[1]);}
          }
          if(l||t||r!==b[2]||bot!==b[3]){clipped++;el.style.clipPath='inset('+[t,b[2]-r,b[3]-bot,l].map(v=>Math.max(0,v)+'px').join(' ')+')';}
        }
        sh.append(el);
      }
      document.documentElement.append(stage);return {assets,clipped};
    },{boxes,paint:probe.paint,mode});
    await page.screenshot({path:file(mode)});await page.evaluate(()=>document.querySelector('#experiment-stage').remove());
  }
  const inventory=await page.evaluate(()=>{
    const copy=document.body.cloneNode(true);copy.querySelectorAll('script').forEach(e=>e.remove());document.body.replaceWith(copy);
    const groups={inline:[],grid:[],assets:[],scroll:[]};for(const el of document.body.querySelectorAll('*')){
      const c=getComputedStyle(el);if(c.display==='inline'||c.display==='inline-block'||c.display==='inline-flex')groups.inline.push(el);
      if(c.display.includes('grid'))groups.grid.push(el);if(el.matches('svg,img,picture'))groups.assets.push(el);
      if(/auto|scroll|hidden|clip/.test(c.overflowX+' '+c.overflowY))groups.scroll.push(el);
    }
    window.groups=groups;window.orig=new Map([...new Set(Object.values(groups).flat())].map(el=>[el,el.getAttribute('style')]));
    return Object.fromEntries(Object.entries(groups).map(([k,v])=>[k,v.length]));
  });
  const geometry={};
  for(const mode of ['intact','inline','grid','assets','scroll','all']){
    geometry[mode]=await page.evaluate(({mode,ref})=>{
      for(const [el,s] of window.orig)if(s===null)el.removeAttribute('style');else el.setAttribute('style',s);
      for(const [k,els] of Object.entries(window.groups))if(mode===k||mode==='all')for(const el of els){
        if(k==='assets')el.style.setProperty('visibility','hidden','important');
        else if(k==='scroll')el.style.setProperty('overflow','visible','important');
        else el.style.setProperty('display','block','important');
      }
      let passed=0;for(const [id,b] of Object.entries(ref)){const el=document.querySelector('[data-duip="'+id+'"]');if(!el)continue;const a=el.getBoundingClientRect();if(Math.max(...[a.x,a.y,a.width,a.height].map((v,i)=>Math.abs(v-b[i])))<=1)passed++;}
      return {passed,total:Object.keys(ref).length};
    },{mode,ref});
    await page.screenshot({path:file('flow-'+mode),animations:'disabled'});
  }
  fs.writeFileSync('home-'+width+'.json',JSON.stringify({width,inventory,controls,geometry}));
