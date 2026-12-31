# How often dui asks the development server of a public app, minute by minute, with main and with this commit, and what a
# browser tab on another page hears. No save is made. No times of work.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0; bad=0; mkdir -p $OUT
unset CARGO_PROFILE_DEV_DEBUG; export CARGO_PROFILE_RELEASE_DEBUG=0; set +e; W=$HOME/trial; mkdir -p $W/web; echo x > $W/web/index.html; echo x > $W/web/x.wasm; export DUI_GPUI_WEB_DIR=$W/web NEXT_TELEMETRY_DISABLED=1 BROWSER=none
MAIN=06d4fdd168446905e4baabba786a095f962788a3
cargo build --release --locked -q -p dui 2>/dev/null && cp target/release/dui $W/dui-change || { echo "BUILD FAILED"; exit 1; }
git fetch -q --depth 1 origin $MAIN && git checkout -q $MAIN && cargo build --release --locked -q -p dui 2>/dev/null && cp target/release/dui $W/dui-main || { echo "BUILD FAILED"; exit 1; }
cmp $W/dui-change $W/dui-main && { echo "THE SAME BINARY"; exit 1; }
npm install --prefix $W/pnpm pnpm@11 > $OUT/pnpm.log 2>&1; export PATH=$W/pnpm/node_modules/.bin:$PATH
mkdir -p $W/store; cd $W/store; git init -q; git fetch -q --depth 1 https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc && git checkout -q FETCH_HEAD; if [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci --no-audit --no-fund; fi > $OUT/store.install 2>&1; echo "install $?"
cat > $W/one.py <<'P'
import json,sys
run,screen=sys.argv[1:]
for f in ('source-model.json','expanded-model.json'):
    p=run+'/'+f; m=json.load(open(p)); m['screens']=[s for s in m['screens'] if s['id']==screen]; m['edges']=[]; assert len(m['screens'])==1; json.dump(m,open(p,'w'))
P
cat > $W/live.py <<'P'
import base64,http.client,json,os,signal,socket,struct,subprocess as sp,sys,threading,time,urllib.parse,urllib.request as rq
import urllib.error; rq.HTTPError=urllib.error.HTTPError
D,screen,T,APP,other,O=os.path.abspath(sys.argv[1]),*sys.argv[2:7]; server=sys.argv[7:]
os.makedirs(O+'/web'); os.makedirs(O+'/home'); open(O+'/web/index.html','w').write('v'); open(O+'/web/v.wasm','w').close()
os.chdir(APP); env=dict(os.environ,NEXT_TELEMETRY_DISABLED='1',DUI_GPUI_WEB_DIR=O+'/web',HOME=O+'/home')
DEV,PX=5494,5495; asked=[]; heard=[]
def pump(a,b):
    try:
        while (d:=a.recv(65536)): b.sendall(d)
    except OSError: pass
    for s in(a,b):
        try: s.shutdown(socket.SHUT_RDWR)
        except OSError: pass
def serve(c):
    # Reads only the first head of a connection and answers with one connection each.
    h=b''
    try:
        while b'\r\n\r\n' not in h:
            d=c.recv(65536)
            if not d: return
            h+=d
    except OSError: return
    line=h.split(b'\r\n')[0].decode('latin1'); asked.append((time.time(),line))
    head,rest=h.split(b'\r\n\r\n',1); up=b'upgrade: websocket' in head.lower()
    if not up: head=b'\r\n'.join(x for x in head.split(b'\r\n') if not x.lower().startswith(b'connection:'))+b'\r\nConnection: close'
    u=socket.create_connection(('localhost',DEV)); u.sendall(head+b'\r\n\r\n'+rest); threading.Thread(target=pump,args=(c,u),daemon=True).start(); pump(u,c)
def proxy():
    s=socket.socket(); s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1); s.bind(('127.0.0.1',PX)); s.listen(256)
    while True: c,_=s.accept(); threading.Thread(target=serve,args=(c,),daemon=True).start()
def up(u,t=90):
    for _ in range(240):
        try: return rq.urlopen(u,timeout=t).read()
        except OSError: time.sleep(.3)
    raise SystemExit('no answer '+u)
class Tab:
    # One Chrome tab over its debugging port; counts the messages that its websockets get
    def __init__(s,url,port=9377):
        s.p=sp.Popen(['google-chrome','--headless=new','--no-sandbox',f'--remote-debugging-port={port}',f'--user-data-dir={O}/chrome','--no-first-run','about:blank'],stdout=sp.DEVNULL,stderr=sp.DEVNULL,start_new_session=True)
        l=json.loads(up(f'http://127.0.0.1:{port}/json/list')); w=[x for x in l if x['type']=='page'][0]['webSocketDebuggerUrl']; path=w.split(str(port),1)[1]
        s.s=socket.create_connection(('127.0.0.1',port)); s.s.sendall(f'GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {base64.b64encode(os.urandom(16)).decode()}\r\nSec-WebSocket-Version: 13\r\n\r\n'.encode()); s.f=s.s.makefile('rb')
        while s.f.readline().strip(): pass
        s.send('Network.enable'); s.send('Page.enable'); s.send('Page.navigate',url=url); threading.Thread(target=s.read,daemon=True).start()
    n=0
    def send(s,m,**k):
        s.n+=1; d=json.dumps(dict(id=s.n,method=m,params=k)).encode(); k4=os.urandom(4); L=len(d); h=bytes([0x81])+(bytes([0x80|L]) if L<126 else bytes([0xfe])+struct.pack('>H',L)); s.s.sendall(h+k4+bytes(b^k4[i%4] for i,b in enumerate(d)))
    def read(s):
        buf=b''
        while (h:=s.f.read(2)):
            L=h[1]&127
            if L==126: L=struct.unpack('>H',s.f.read(2))[0]
            elif L==127: L=struct.unpack('>Q',s.f.read(8))[0]
            buf+=s.f.read(L)
            if h[0]&128:
                m=json.loads(buf); buf=b''
                if m.get('method')=='Network.webSocketFrameReceived': heard.append((time.time(),m['params']['response']['payloadData'][:120]))
ps=[]
try:
    threading.Thread(target=proxy,daemon=True).start()
    ps.append(sp.Popen(server,env=env,stdout=open(O+'/dev.log','w'),stderr=sp.STDOUT,start_new_session=True)); up(f'http://localhost:{DEV}'+screen); up(f'http://localhost:{DEV}{other}')
    tab=Tab(f'http://localhost:{DEV}{other}'); ps.append(tab.p)
    run=json.loads(sp.run([D,'map','.'],env=env,stdout=sp.PIPE,stderr=open(O+'/map.err','w'),check=True).stdout)['output']
    ps.append(sp.Popen([D,'serve',run,'--port','5496','--server',f'http://localhost:{PX}'],env=env,stdout=open(O+'/serve.log','w'),stderr=sp.STDOUT,start_new_session=True)); b='http://127.0.0.1:5496'; up(b+'/'); key=json.loads(up(b+'/archive/runs.json'))[0]['key']; t0=time.time(); since=None; seen=None; stop=None; stops=0
    LONG=float(os.environ['LONG']); body=b''
    while time.time()-t0<LONG:
        q=dict(run=key,screen='route:'+screen,width=1440,height=920,viewer='m')
        if since is not None: q['since']=since
        try: d=json.loads(rq.urlopen(b+'/api/live?'+urllib.parse.urlencode(q),timeout=90).read())
        except rq.HTTPError as e:
            now=e.read()[:300]
            if now!=body: body=now; print(round(time.time()-t0,1),'HTTP',e.code,body.decode('utf-8','replace'),flush=True)
            time.sleep(1); continue
        since=d.get('revision')
        for s in d.get('screens',[]):
            k=(s['condition'],(s.get('picture') or {}).get('number'),(s.get('reason') or '')[:330])
            if s['screen']=='route:'+screen and k!=seen:
                seen=k; print(round(time.time()-t0,1),*k,flush=True); stop=time.time() if k[0]=='failed' else None; stops+=k[0]=='failed'
                n=k[1]
                if n is not None: open(f'{O}/m{n}.json','wb').write(up(f"{b}/api/live/model?number={n}"))
    end=time.time(); m=int(LONG//60); route=lambda l: l.split(' ')[1].split('?')[0]
    page=lambda l: l.startswith('GET /') and '.' not in route(l) and '/_next/' not in l and '/@' not in l and '/src/' not in l
    print('state at the end',seen,'stops',stops)
    print('minute | requests of dui | documents of this screen | documents of all screens | different screens | messages to the tab')
    for i in range(m):
        x=[r[1] for r in asked if t0+60*i<=r[0]<t0+60*i+60]; y=[r for r in heard if t0+60*i<=r[0]<t0+60*i+60]; p=[route(l) for l in x if page(l)]
        print(i+1,'|',len(x),'|',p.count(screen),'|',len(p),'|',len(set(p)),'|',len(y))
    print('tab heard in all',len(heard))
finally:
    for p in ps[::-1]:
        try: os.killpg(p.pid,signal.SIGTERM); p.wait(20)
        except Exception as e: print(e)
P
for d in main change; do echo "== next dev / $d"; LONG=600 timeout 1200 python3 $W/live.py $W/dui-$d / $W $W/store /users $OUT/next_$d node_modules/.bin/next dev -p 5494 -H localhost < /dev/null; echo "exit $?"; rm -rf $W/store/.next; done
mkdir -p $W/admin; cd $W/admin; git init -q; git fetch -q --depth 1 https://github.com/satnaing/shadcn-admin.git e16c87f213a5ba5e45964e9b67c792105ec74d26 && git checkout -q FETCH_HEAD; pnpm install --frozen-lockfile > $OUT/admin.install 2>&1; echo "admin install $?"
for d in main change; do echo "== vite / $d"; LONG=300 timeout 900 python3 $W/live.py $W/dui-$d / $W $W/admin /users $OUT/vite_$d node_modules/.bin/vite --port 5494 --strictPort --host localhost < /dev/null; echo "exit $?"; done
rm -rf $OUT/*/chrome $OUT/*/home $OUT/*/web; echo "END bad=$bad"; exit $bad
