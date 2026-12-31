# A page that loops in a real "next dev" while other pages are compiled: how often dui opens it in 120 s without a save,
# before and after the change, and that a repair brings it back. Counts, no times of work.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_DEBUG=0 NEXT_TELEMETRY_DISABLED=1 BROWSER=none; mkdir -p $OUT
MAIN=7adbe6b9f28df5c2c0322c5c121a0b5b4401347c; W=$HOME/work; mkdir -p $W; H=$PWD
cargo build --release --locked -q -p dui && cp target/release/dui $W/dui-head || { echo "BUILD FAILED"; exit 1; }
git fetch -q --depth 1 origin $MAIN && git worktree add -q --detach $HOME/main $MAIN && { [ ! -d node_modules ] || cp -r node_modules $HOME/main/; }
(cd $HOME/main && cargo build --release --locked -q -p dui --target-dir $H/target) && cp target/release/dui $W/dui-main || { echo "BUILD FAILED"; exit 1; }
cmp -s $W/dui-main $W/dui-head && { echo "the two builds are the same"; exit 1; }
set +e; A=$W/app; mkdir -p $A/app; cd $A
echo '{"name":"loops","private":true,"scripts":{"dev":"next dev","build":"next build"}}' > package.json
printf 'node_modules\n.next\nnext-env.d.ts\n.dui\n' > .gitignore
npm install --no-audit --no-fund next@latest react@latest react-dom@latest typescript@5 @types/react @types/node > $OUT/install.log 2>&1; echo "install $?"; node -p '"next "+require("next/package.json").version'
echo 'export default function Layout({ children }: { children: React.ReactNode }) { return <html lang="en"><body>{children}</body></html>; }' > app/layout.tsx
cat > $W/loop.tsx <<'P'
"use client";
import { useEffect, useState } from "react";
export default function Page() {
  const [words, say] = useState("Starting");
  useEffect(() => { for (;;); say("Never"); }, []);
  return <main><h1>Board</h1><p>{words}</p></main>;
}
P
sed 's/for (;;); say("Never")/say("Repaired")/' $W/loop.tsx > $W/good.tsx; cmp -s $W/loop.tsx $W/good.tsx && exit 1
for p in one two three four; do mkdir -p app/$p; printf '"use client";\nimport { useState } from "react";\nexport default function Page() { const [n, set] = useState(0); return <main><h1>Page %s</h1><button onClick={() => set(n + 1)}>{n}</button></main>; }\n' $p > app/$p/page.tsx; done
for p in late1 late2 late3; do mkdir -p app/$p; echo "export function GET() { return new Response('$p'); }" > app/$p/route.ts; done
cp $W/loop.tsx app/page.tsx; git init -q; git add .; git -c user.name=t -c user.email=t@example.com commit -qm app
cat > $W/count.py <<'P'
import hashlib,json,os,shutil,signal,socket,subprocess as sp,sys,threading,time,urllib.parse,urllib.request as rq
D,O,W=sys.argv[1:4]; server=sys.argv[4:]; DEV,PX,VW=5494,5495,5496
os.makedirs(O+'/web'); os.makedirs(O+'/home'); open(O+'/web/index.html','w').write('v'); open(O+'/web/v.wasm','w').close()
env=dict(os.environ,DUI_GPUI_WEB_DIR=O+'/web',HOME=O+'/home'); asked=[]; files=set(); changed=[]; T0=time.time()
def pump(a,b):
    try:
        while (d:=a.recv(65536)): b.sendall(d)
    except OSError: pass
    for s in(a,b):
        try: s.shutdown(socket.SHUT_RDWR)
        except OSError: pass
def serve(c):
    h=b''
    try:
        while b'\r\n\r\n' not in h:
            d=c.recv(65536)
            if not d: return
            h+=d
    except OSError: return
    head,rest=h.split(b'\r\n\r\n',1); low=head.lower(); path=head.split(b' ')[1].decode('latin1')
    # What dui asks itself is identity and close; everything else is a page.
    own=b'accept-encoding: identity' in low and b'connection: close' in low
    asked.append((time.time(),path,own))
    if path.startswith('/_next/static/'): files.add(path)
    if b'upgrade: websocket' not in low: head=b'\r\n'.join(x for x in head.split(b'\r\n') if not x.lower().startswith(b'connection:'))+b'\r\nConnection: close'
    try: u=socket.create_connection(('localhost',DEV)); u.sendall(head+b'\r\n\r\n'+rest)
    except OSError: c.close(); return
    threading.Thread(target=pump,args=(c,u),daemon=True).start(); pump(u,c)
def proxy():
    s=socket.socket(); s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1); s.bind(('127.0.0.1',PX)); s.listen(256)
    while True: c,_=s.accept(); threading.Thread(target=serve,args=(c,),daemon=True).start()
def watch():
    # Which script or stylesheet has another text now, looked at beside dui.
    known={}
    while True:
        for f in sorted(files):
            try: h=hashlib.sha256(rq.urlopen(f'http://localhost:{DEV}'+f,timeout=20).read()).hexdigest()[:10]
            except OSError as e: h=str(e)
            if known.setdefault(f,h)!=h: changed.append((time.time(),f)); known[f]=h
        time.sleep(2)
def up(u,t=90):
    for _ in range(240):
        try: return rq.urlopen(u,timeout=t).read()
        except OSError: time.sleep(.3)
    raise SystemExit('no answer '+u)
ps=[]; bad=0
try:
    shutil.copy(W+'/loop.tsx','app/page.tsx'); shutil.rmtree('.next',ignore_errors=True)
    for f in(proxy,watch): threading.Thread(target=f,daemon=True).start()
    ps.append(sp.Popen(server,env=env,stdout=open(O+'/dev.log','w'),stderr=sp.STDOUT,start_new_session=True)); up(f'http://localhost:{DEV}/')
    print('changed in git after the start:',sp.run(['git','status','--short'],stdout=sp.PIPE,text=True).stdout.split('\n')[:5])
    run=json.loads(sp.run([D,'map','.'],env=env,stdout=sp.PIPE,stderr=open(O+'/map.err','w'),check=True).stdout)['output']
    ps.append(sp.Popen([D,'serve',run,'--port',str(VW),'--server',f'http://localhost:{PX}'],env=env,stdout=open(O+'/serve.log','w'),stderr=sp.STDOUT,start_new_session=True)); b=f'http://127.0.0.1:{VW}'; up(b+'/'); key=json.loads(up(b+'/archive/runs.json'))[0]['key']; t0=time.time(); at=lambda t:round(t-t0,1)
    cards={}
    def look():
        q=dict(run=key,screen='route:/',width=1440,height=920,viewer='m')
        d=json.loads(rq.urlopen(b+'/api/live?'+urllib.parse.urlencode(q),timeout=90).read())
        for s in d.get('screens',[]):
            k=(s['condition'],(s.get('picture') or {}).get('number'),(s.get('reason') or '')[:200])
            if cards.get(s['screen'])!=k: cards[s['screen']]=k; print(at(time.time()),s['screen'],*k,flush=True)
        return cards.get('route:/',('',None,''))
    while look()[0]!='failed' and time.time()-t0<180: time.sleep(.3)
    if cards['route:/'][0]!='failed': raise SystemExit('the loop never showed')
    first=time.time(); late=[(40,'late1'),(65,'late2'),(90,'late3')]
    while time.time()-first<120:
        look(); time.sleep(.3)
        if late and time.time()-first>late[0][0]: p=late.pop(0)[1]; print(at(time.time()),'compiles',p,up(f'http://localhost:{DEV}/{p}')[:9])
    end=time.time(); docs=[at(t) for t,p,own in asked if p=='/' and not own]; again=[d for d in docs if at(first)<d<at(end)]
    print(f'OPENINGS of the page: all {docs}; in the 120 s after the first end: {len(again)} {again}')
    print('dui asked for its document in that time',len([1 for t,p,own in asked if p=='/' and own and first<t<end]),'times; for scripts',len([1 for t,p,own in asked if p.startswith('/_next/') and own and first<t<end]))
    print('files that changed in that time',[(at(t),f[:110]) for t,f in changed if first<t<end][:20])
    print('changed in git',sp.run(['git','status','--short'],stdout=sp.PIPE,text=True).stdout.split('\n')[:5])
    shutil.copy(W+'/good.tsx','app/page.tsx'); saved=time.time(); before=len(asked)
    while (k:=look())[0]!='current' and time.time()-saved<150: time.sleep(.3)
    ok=k[0]=='current' and b'Repaired' in up(f"{b}/api/live/model?number={k[1]}"); bad=not ok
    print('REPAIR shows' if ok else 'REPAIR DOES NOT SHOW',k,'openings after it',len([1 for t,p,own in asked[before:] if p=='/' and not own]))
finally:
    for p in ps[::-1]:
        try: os.killpg(p.pid,signal.SIGTERM); p.wait(20)
        except Exception as e: print(e)
sys.exit(bad)
P
bad=0
for b in main head; do for k in turbopack webpack; do echo "== $b, next dev --$k"; timeout 700 python3 $W/count.py $W/dui-$b $OUT/$b-$k $W node_modules/.bin/next dev --$k -p 5494 -H localhost < /dev/null; c=$?; echo "exit $c"; [ $b = main ] || [ $c = 0 ] || bad=1; done; done
rm -rf $OUT/*/home $OUT/*/web; echo "END bad=$bad"; exit $bad
