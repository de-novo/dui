"""followcost.py OLD NEW REPO [ROUNDS]: follow the refresh page of the fixtures with both builds, alternately, each in an
empty HOME. One save of details.js runs one path again, one of refresh.js all three. Prints seconds from the save to the
graph, worker processes, user space instructions of the follower and its children, and whether the graphs are the same."""
import ctypes,struct,json,os,shutil,statistics as st,subprocess,sys,tempfile,time,signal
old,new,R=map(os.path.abspath,sys.argv[1:4]); N=int(sys.argv[4]) if len(sys.argv)>4 else 3
fx=R+"/fixtures/state-replay/"; real=shutil.which("node"); res={"old":[],"new":[]}; graphs={"old":set(),"new":set()}
src=tempfile.mkdtemp(); shutil.copy(fx+"refresh.html",src+"/index.html"); shutil.copy(fx+"catalog.built.css",src)
subprocess.run([real,R+"/node_modules/typescript/bin/tsc","--ignoreConfig","--target","es2022","--module","esnext","--skipLibCheck","--outDir",src,fx+"refresh.ts"],check=True)
def one(v,exe):
    h=tempfile.mkdtemp(); d=h+"/dist"; shutil.copytree(src,d); os.mkdir(h+"/bin"); c=h+"/count"
    open(h+"/bin/node","w").write(f'#!/bin/sh\necho x >> {c}\nexec {real} "$@"\n'); os.chmod(h+"/bin/node",0o755)
    env=dict(os.environ,HOME=h,DUI_REMOTE_CACHE=h+"/c"); m=json.loads(subprocess.run([exe,"--offline","map",d],env=env,capture_output=True).stdout)["output"]+"/source-model.json"
    open(h+"/i.json","w").write('{"states":{"default":{}}}'); env["PATH"]=h+"/bin:"+env["PATH"]
    cmd=[exe,"--offline","expand",m,"--component","index.html#document","--execute","--width","390","--height","844","--inputs",h+"/i.json","--explore","--explore-depth","1","--explore-runs","3","--follow","--out",h+"/f.json"]
    r,w=os.pipe()
    p=subprocess.Popen(["sh","-c",'read x <&3; exec 3<&-; exec "$@"',"sh",*cmd],env=env,stdout=subprocess.PIPE,text=True,pass_fds=(),preexec_fn=lambda:os.dup2(r,3),close_fds=False)
    a=bytearray(128); struct.pack_into("IIQQQQQ",a,0,0,128,1,0,0,0,(1<<1)|(1<<5)|(1<<6)); fd=ctypes.CDLL(None,use_errno=True).syscall(298,(ctypes.c_char*128).from_buffer(a),p.pid,-1,-1,0)
    # A virtual machine may have no instruction counter.
    read=lambda:struct.unpack("Q",os.read(fd,8))[0] if fd>=0 else 0; os.write(w,b"x\n"); os.close(w); os.close(r); row={}
    def step(name,edit):
        open(c,"w").close(); t0=time.time(); n0=read()
        if edit:
            s=open(d+"/"+edit[0]).read(); assert edit[1] in s; open(h+"/next","w").write(s.replace(*edit[1:])); os.rename(h+"/next",d+"/"+edit[0])
        o=json.loads(p.stdout.readline())
        while o["status"]=="waiting": print("waiting",v,name,o["reason"]); o=json.loads(p.stdout.readline())
        assert o["status"]=="ok",o
        row[name+" s"]=time.time()-t0; row[name+" workers"]=len(open(c).readlines()); row[name+" Minstr"]=(read()-n0)/1e6
        graphs[v].add((name,open(h+"/f.json").read()))
    step("start",None); time.sleep(1); step("save 1 path",("details.js","Details","Blue")); time.sleep(1); step("save all",("refresh.js","Summary","Overview"))
    p.terminate(); p.wait(); subprocess.run(["pkill","-f",h]); shutil.rmtree(h,ignore_errors=True); return row
for k in range(N+1):
    for v,e in (("old",old),("new",new))[::1 if k%2 else -1]:
        r=one(v,e)
        if k: res[v].append(r)
for key in res["old"][0]:
    f=lambda v:(lambda x:f"{st.median(x):.1f} [{min(x):.1f}-{max(x):.1f}]")([r[key] for r in res[v]])
    print(f"{key:24}{f('old'):>32} -> {f('new')}")
print("graphs: old",len(graphs["old"]),"new",len(graphs["new"]),"same",graphs["old"]==graphs["new"])
