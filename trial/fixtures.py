#!/usr/bin/env python3
"""fixtures.py OLD NEW REPO [ROUNDS] [ONLY...]: explore every fixture of fixtures/state-replay with both builds,
alternately. Prints processes per path, median wall and processor seconds and whether the whole graph is the same."""
import json,os,resource,shutil,statistics as st,subprocess,sys,tempfile,time
old,new,R=map(os.path.abspath,sys.argv[1:4]); N=int(sys.argv[4]) if len(sys.argv)>4 else 1; only=sys.argv[5:]
fx=R+"/fixtures/state-replay/"; real=shutil.which("node"); top=tempfile.mkdtemp()
def var(ix,edit=None):
    p=json.load(open(fx+"variants.json")); e=p["states"]["default"]["execution"]; e["variants"]=[e["variants"][i] for i in ix]
    if edit: edit(e)
    return p
free={"states":{"default":{"execution":{}}}}
J=lambda n: json.load(open(fx+n))
V=("variants.html","variants.ts","catalog.built.css"); D="390x844"; W="1440x920"; noplan=lambda e:e.pop("replay")
C=[(f"variants-{a[0]}",V,var(a+[8,9]),len(a)+1,1,s) for s in(D,W) for a in([0,1,2],[3,4],[5,6,7])]+[
 ("variants-retry",V,var([2]),5,1,D),("variants-no-plan",V,var([3,0,8],noplan),3,1,D),("variants-no-plan-deep",V,var([3,0,1,2,5],noplan),6,2,D),
 ("variants-missing",V,var([3],lambda e:e["resources"].pop("/items")),2,1,D),("shrinking",("shrinking.html","shrinking.ts","shrinking.built.css"),"shrinking.json",4,2,D)]
for n,html,ts,css,i in(("catalog","index.html","client.ts","catalog.built.css","inputs.json"),("cached","cached.html","cached.ts","catalog.built.css","cached.json"),("choices","choices.html","choices.ts","catalog.built.css","choices.json"),("focus","focus.html","focus.ts","catalog.built.css","focus.json"),("history","history.html","history.ts","catalog.built.css","history.json"),("keyboard","keyboard.html","keyboard.ts","catalog.built.css","keyboard.json"),("pointer","pointer.html","pointer.ts","pointer.built.css","pointer.json"),("refresh","refresh.html","refresh.ts","catalog.built.css",None),("schedule","schedule.html","schedule.ts","catalog.built.css","schedule.json"),("targets","targets.html","targets.ts","targets.built.css","targets.json")):
    if i: C+=[(n,(html,ts,css),i,2,1,s) for s in(D,W)]
    C.append((n+"-no-plan",(html,ts,css),free,4,2,D))
def run(v,exe,home,model,plan,runs,depth,size,k):
    b=f"{top}/bin.{v}"; c=f"{top}/count.{v}"
    if not os.path.exists(b):
        os.mkdir(b); open(b+"/node","w").write(f'#!/bin/sh\necho x >> {c}\nexec {real} "$@"\n'); os.chmod(b+"/node",0o755)
    open(c,"w").close(); g=f"{home}/{v}.json"; w,h=size.split("x"); i=home+"/inputs.json"; json.dump(plan,open(i,"w"))
    if os.path.exists(g): os.remove(g)
    cpu=lambda: sum(resource.getrusage(resource.RUSAGE_CHILDREN)[:2]); c0=cpu(); s=time.time(); r=subprocess.run([exe,"--offline","expand",model,"--component","index.html#document","--execute","--width",w,"--height",h,"--explore","--explore-runs",str(runs),"--explore-depth",str(depth),"--inputs",i,"--out",g],env=dict(os.environ,HOME=home,DUI_REMOTE_CACHE=home+"/c",PATH=b+":"+os.environ["PATH"]),capture_output=True,text=True)
    dt=time.time()-s; o=json.loads(r.stdout or "{}"); e=o.get("exploration")
    return dict(s=dt,cpu=cpu()-c0,n=len(open(c).readlines()),paths=e and e["attempts"],why=o.get("reason"),raw=open(g).read() if os.path.exists(g) else None)
def reasons(o):
    g=json.loads(o["raw"]) if o["raw"] else {}; return [x["reason"] for x in g.get("failed",[])]
print(f"{'fixture':24}{'size':>9} paths  processes/path     wall s        cpu s           graph")
for name,(html,ts,css),plan,runs,depth,size in C:
    if (only and not any(name.startswith(o) for o in only)) or not os.path.exists(fx+html): continue
    home=tempfile.mkdtemp(dir=top); d=home+"/dist"; os.mkdir(d); shutil.copy(fx+html,d+"/index.html"); shutil.copy(fx+css,d)
    subprocess.run([real,R+"/node_modules/typescript/bin/tsc","--ignoreConfig","--target","es2022","--module","esnext","--skipLibCheck","--outDir",d,fx+ts],check=True)
    if isinstance(plan,str): plan=J(plan)
    m=json.loads(subprocess.run([new,"--offline","map",d],env=dict(os.environ,HOME=home,DUI_REMOTE_CACHE=home+"/c"),capture_output=True).stdout)["output"]+"/source-model.json"
    O,E=[],[]
    for k in range(N):
        for v in(("old",old,O),("new",new,E))[::1 if k%2==0 else -1]: v[2].append(run(v[0],v[1],home,m,plan,runs,depth,size,k))
    o,e=O[0],E[0]; stable=len({x["raw"] for x in O})==1 and len({x["raw"] for x in E})==1
    pp=lambda x: f"{x['n']/x['paths']:.2f}" if x["paths"] else "-"
    verdict="same" if o["raw"]==e["raw"] and o["raw"] else "DIFFERENT"
    if not o["raw"] and not e["raw"]: verdict="none: "+str(o["why"])[:60]+" / "+str(e["why"])[:60]
    if not stable: verdict+=" (varies between rounds)"
    if verdict.startswith("DIFF"): verdict+=f" failed {reasons(o)} -> {reasons(e)}; {o['why']} -> {e['why']}"
    print(f"{name:24}{size:>9} {o['paths']}/{e['paths']}  {pp(o)} -> {pp(e)}  {st.median(x['s'] for x in O):6.2f} -> {st.median(x['s'] for x in E):5.2f}  {st.median(x['cpu'] for x in O):6.2f} -> {st.median(x['cpu'] for x in E):5.2f}  {verdict}",flush=True)
    if os.environ.get("KEEP"):
        for v,x in(("old",o),("new",e)): open(f"{os.environ['KEEP']}/{name}-{size}.{v}.json","w").write(x["raw"] or "")
shutil.rmtree(top)
