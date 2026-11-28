from pathlib import Path
import sys
root=Path(sys.argv[1])
p=root/'apps/canvas/src/features/model/ApproximateModelFrame.tsx';s=p.read_text()
a='  const host = useRef<HTMLDivElement>(null);';assert s.count(a)==1
s=s.replace(a,a+'\n  const previousMarkup=useRef("");')
a='    shadow.innerHTML = render.markup;'
s=s.replace(a,'''    const next=render.markup,old=previousMarkup.current; previousMarkup.current=next;
    if(new URLSearchParams(location.search).get("textMount")==="1" && old && old!==next){
      let left=0,tail=0;
      while(left<old.length && left<next.length && old[left]===next[left])left++;
      while(tail<old.length-left && tail<next.length-left && old[old.length-1-tail]===next[next.length-1-tail])tail++;
      const start=old.lastIndexOf(">",left-1)+1,end=old.indexOf("<",old.length-tail);
      const endNext=end+next.length-old.length;
      const previous=old.slice(start,end),replacement=next.slice(start,endNext);
      if(start>0 && end>=old.length-tail && /^[^<>&]+$/.test(previous) && /^[^<>&]+$/.test(replacement) &&
         old.slice(0,start)+replacement+old.slice(end)===next){
        let count=0,node:Text|undefined;
        const walker=document.createTreeWalker(shadow,NodeFilter.SHOW_TEXT);
        for(let n=walker.nextNode();n;n=walker.nextNode()){
          if(n.textContent===previous && n.parentElement?.tagName!=="STYLE"){count++;node=n as Text;}
        }
        if(count===1 && node){node.data=replacement;return;}
      }
    }
    shadow.innerHTML=next;''')
p.write_text(s)
