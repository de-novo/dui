"""graphdiff.py FOLDER: every value that differs between NAME.old.json and NAME.new.json."""
import glob,json,sys
def diff(a,b,p=""):
    if isinstance(a,dict) and isinstance(b,dict):
        for k in sorted(set(a)|set(b)): yield from diff(a.get(k),b.get(k),p+"/"+k)
    elif isinstance(a,list) and isinstance(b,list) and len(a)==len(b):
        for i,(x,y) in enumerate(zip(a,b)): yield from diff(x,y,p+f"/{i}")
    elif a!=b: yield p,json.dumps(a)[:160],json.dumps(b)[:160]
for o in sorted(glob.glob(sys.argv[1]+"/*.old.json")):
    a,b=(open(x).read() for x in(o,o.replace(".old.",".new.")))
    if a==b or not a or not b: continue
    l=list(diff(json.loads(a),json.loads(b))); print("GRAPH",o.split("/")[-1],len(l),"values differ")
    for x in l[:25]: print("   ",*x)
