sudo apt-get update >/dev/null; sudo apt-get install -y --no-install-recommends fonts-dejavu-core fonts-liberation libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers >/dev/null
set -x
cat > /tmp/probe.py <<"PYEOF"
import json,subprocess,sys,os
out=os.environ['OUT']+'/probe'; os.makedirs(out,exist_ok=True)
loc={"file":"src/T.tsx","line":1,"column":1,"start":0,"end":1}
frm={"syntax":"inline","text":"x","location":loc}
kw=lambda v:{"kind":"keyword","value":v}
px=lambda v:{"kind":"length","value":v,"unit":"px"}
un={"kind":"unresolved","text":"var(--x)","reason":"not proven"}
col=lambda h:{"kind":"color","value":h}
def el(i,tag,style={},kids=[],**k):
    return {"kind":"element","id":i,"tag":tag,"style":[{"property":p,"value":v,"from":frm} for p,v in style.items()],"children":kids,"location":loc,**k}
txt=lambda i,v:{"kind":"text","id":i,"value":v,"location":loc}
box={"width":px(80),"height":px(40),"background":col("#ff0000")}
C={
'package_childless':el('t','Overlay',box,module='example-package'),
'package_children':el('t','Meta',{},[txt('x','visible Meta')],module='example-package'),
'transform_origin_unknown':el('t','div',{**box,"transform":{"kind":"transform","operations":[{"rotate":{"degrees":45}}]},"transformOriginX":un}),
'wrap_unknown':el('t','div',{"width":px(60),"overflowWrap":un},[txt('x','Averyveryverylongword')]),
'fit_unknown':el('t','img',{"width":px(80),"height":px(40),"replacedContentFit":un},props={"src":{"kind":"literal","value":"missing.png"}}),
'canvas':el('t','canvas',{"width":px(80),"height":px(40)},[txt('x','fallback')]),
'visibility_unknown':el('t','div',{**box,"visibility":un},[txt('x','abc')]),
'outline_unknown':el('t','button',{**box,"outlineStyle":un},[txt('x','abc')]),
'expression':el('t','p',{},[txt('x','before '),{"kind":"expression","id":"e","text":"projectLabel()","reason":"unproven","location":loc}]),
'color_unknown_link':el('t','a',{"color":un},[txt('x','abc')],props={"href":{"kind":"literal","value":"/x"}}),
'marker_unknown':el('t','ul',{"listStyleType":un},[el('li','li',{},[txt('x','abc')])]),
'table_no_grow':el('t','div',{**box,"gridAutoFlow":un,"display":kw("grid")},[]),
'background_unknown':el('t','div',{"width":px(80),"height":px(40),"background":un}),
'width_unknown':el('t','div',{"width":un,"height":px(40),"background":col("#ff0000")}),
}
lines=[]
for n,t in C.items():
    root=el('root','div',{"width":px(300),"height":px(200)},[t])
    m={"schemaVersion":1,"extractor":{"name":"probe","version":"0"},"files":[{"path":"src/T.tsx","language":"typescript","sha256":"0"*64}],"documentStyle":{"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"},"components":[{"id":"root","name":"root","location":loc,"root":root}]}
    json.dump(m,open(f'{out}/{n}.json','w')); lines.append(f'{out}/{n}.json\t{out}/{n}.png\t390\t844')
open(out+'/jobs.tsv','w').write('\n'.join(lines))
b=sys.argv[1]
r=subprocess.run(['nice',b,out+'/jobs.tsv'],capture_output=True,text=True,timeout=600); print(r.returncode,r.stdout[-500:],r.stderr[-800:])
for n in C:
    try:
        j=json.load(open(f'{out}/{n}.png.json'))
        print('==',n,{k:([(i.get('property'),i.get('reason','')[:90]) for i in v if isinstance(i,dict)] if isinstance(v,list) else str(v)[:120]) for k,v in j.items() if v})
    except Exception as e: print('==',n,repr(e))
PYEOF
(cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml an_unknown_ 2>&1 | tee "$OUT/test.txt" | grep -E "^test |test result: F|error")
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target 2>&1 | tail -3
python3 /tmp/probe.py adapters/render-gpui/target/debug/draw-models 2>&1 | tee "$OUT/probe.txt"
