"""oldgraph.py OLD NEW REPO: search with the old build, restore each path of its graph with both."""
import json,os,shutil,subprocess,sys,tempfile
old,new,R=map(os.path.abspath,sys.argv[1:4]); fx=R+"/fixtures/state-replay/"
C=(("refresh","catalog","",3),("targets","targets","targets.json",2),("keyboard","catalog","keyboard.json",1),("keyboard","catalog","",3),("schedule","catalog","schedule.json",2),("pointer","pointer","pointer.json",2),("shrinking","shrinking","shrinking.json",3),("history","catalog","history.json",2),("cached","catalog","cached.json",2))
for name,css,inp,n,(W,H) in ((*c,s) for c in C for s in(("390","844"),("1440","920"))):
    h=tempfile.mkdtemp(); d=h+"/dist"; os.mkdir(d); shutil.copy(fx+name+".html",d+"/index.html"); shutil.copy(fx+css+".built.css",d)
    subprocess.run(["node",R+"/node_modules/typescript/bin/tsc","--ignoreConfig","--target","es2022","--module","esnext","--skipLibCheck","--outDir",d,fx+name+".ts"],check=True)
    env=dict(os.environ,HOME=h,DUI_REMOTE_CACHE=h+"/c"); m=json.loads(subprocess.run([old,"--offline","map",d],env=env,capture_output=True).stdout)["output"]+"/source-model.json"
    open(h+"/i.json","w").write(open(fx+inp).read() if inp else '{"states":{"default":{}}}')
    base=["--offline","expand",m,"--component","index.html#document","--execute","--width",W,"--height",H,"--inputs",h+"/i.json"]
    subprocess.run([old]+base+["--explore","--explore-depth","1","--explore-runs",str(n),"--out",h+"/g.json"],env=env,capture_output=True)
    g=json.load(open(h+"/g.json")); print(name,W,inp or "no plan","paths",[r["id"] for r in g["replays"]],"failed",[x["reason"] for x in g["failed"]])
    for r in g["replays"]:
        for v,e in(("old",old),("new",new)):
            o=subprocess.run([e]+base+["--replay",h+"/g.json","--replay-id",r["id"],"--out",h+"/r.json"],env=env,capture_output=True,text=True); j=json.loads(o.stdout or "{}"); print("   ",r["id"],v,o.returncode,j.get("reason") or j.get("replay"),flush=True)
