# Three pages of one public app stay open side by side: how often dui opens them until they are current, at rest and after one save. Counts, no times.
REPO=shadcnstore/shadcn-dashboard-landing-template PIN=148234476980e909d85cd857f4e25ad3407c01bc PAGES="/ /landing /settings/account" SAVE=/settings/account
set +e; set -uo pipefail
D=$PWD W=$HOME/work; mkdir -p $W/web $W/h $W/app; export CARGO_PROFILE_RELEASE_DEBUG=0
npm install --prefix $W/pnpm pnpm@11 > $OUT/pnpm.log 2>&1; export PATH=$W/pnpm/node_modules/.bin:$PATH
(cd $W/app; git init -q; git fetch -q --depth 1 https://github.com/$REPO.git $PIN && git checkout -q FETCH_HEAD; if [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci --no-audit --no-fund; fi > $OUT/install.log 2>&1; echo "install $?") & a=$!
npm ci --no-audit --no-fund > $OUT/npm.log 2>&1; cargo build --release --locked -p dui > $OUT/build.log 2>&1 || { tail -30 $OUT/build.log; exit 5; }; wait $a
echo "<!doctype html>" > $W/web/index.html; printf '\0asm\1\0\0\0' > $W/web/v.wasm; export HOME=$W/h DUI_GPUI_WEB_DIR=$W/web NEXT_TELEMETRY_DISABLED=1 BROWSER=none
cat > $W/count.py <<'P'
import re,socket,sys,threading,time
port,to,log=int(sys.argv[1]),int(sys.argv[2]),open(sys.argv[3],'a',buffering=1)
def pump(a,b,note):
    try:
        while True:
            d=a.recv(65536)
            if not d: break
            if note:
                m=re.match(rb'([A-Z]+) (\S+) HTTP/1',d)
                if m: log.write(f'{time.time():.2f} {m[1].decode()} {m[2].decode()} {"ws" if b"websocket" in d.lower() else "-"}\n')
            b.sendall(d)
    except OSError: pass
    for s in (a,b):
        try: s.shutdown(socket.SHUT_RDWR)
        except OSError: pass
def one(c):
    try: s=socket.create_connection(('127.0.0.1',to))
    except OSError:
        try: s=socket.create_connection(('::1',to))
        except OSError: c.close(); return
    threading.Thread(target=pump,args=(c,s,True),daemon=True).start(); pump(s,c,False)
l=socket.create_server(('127.0.0.1',port),backlog=256)
while True: threading.Thread(target=one,args=(l.accept()[0],),daemon=True).start()
P
cat > $W/watch.py <<'P'
import collections,json,re,sys,time,urllib.parse,urllib.request
base,log,app,*pages=sys.argv[1:]; get=lambda p: json.load(urllib.request.urlopen(base+p,timeout=120)); run=get('/archive/runs.json')[0]['key']
def card(p):
    q=urllib.parse.urlencode({'run':run,'screen':'route:'+p,'width':390,'height':844,'viewer':'v'+str(pages.index(p))})
    return {c['screen']:c for c in get('/api/live?'+q)['screens']}
def look():
    alls=[card(p) for p in pages]; return {p:alls[i].get('route:'+p,{}) for i,p in enumerate(pages)},alls[0]
def seen(a,b):
    rows=[l.split() for l in open(log)]; rows=[r for r in rows if a<=float(r[0])<b]; c=collections.Counter(r[2].split('?')[0] for r in rows if r[3]!='ws')
    return {'documents':{p:c[p] for p in pages},'connections for updates':sum(r[3]=='ws' for r in rows),'all requests':len(rows)}
def number(c): return (c.get('picture') or {}).get('number')
def fonts(c): return len(set(re.findall(r'asset-[0-9a-f]{64}\.\w+',urllib.request.urlopen(f"{base}/api/live/model?number={number(c)}").read().decode()))) if number(c) else None
def until(done,limit):
    t=time.time()
    while time.time()-t<limit:
        now,rest=look()
        if done(now,rest): return now,rest,True
        time.sleep(1)
    return now,rest,False
bad=0; current=lambda now,_: all(c.get('condition')=='current' for c in now.values())
def rest(what,seconds):
    global bad
    # The other cards of the app are loaded once each; their questions are not of these pages.
    t=time.time(); a,_=look(); changes=collections.Counter()
    while time.time()-t<seconds:
        now,_=look()
        for p in pages: changes[p]+=(number(now[p]),now[p].get('condition'))!=(number(a[p]),a[p].get('condition'))
        a=now; time.sleep(1)
    s=seen(t,time.time()); print(what,s,'| changes of the cards',dict(changes),'|',{p:(c.get('condition'),fonts(c)) for p,c in a.items()},flush=True)
    bad+=sum(s['documents'].values())+sum(changes.values())
t0=time.time(); now,all0,ok=until(current,600); print('three current' if ok else 'NOT CURRENT',seen(t0,time.time()),{p:(c.get('condition'),c.get('reason'),fonts(c)) for p,c in now.items()},flush=True); bad+=not ok
t1=time.time(); _,all0,ok=until(lambda now,rest: all(c['condition'] not in('loading','computing') for c in rest.values()),420); print('other cards done' if ok else 'other cards still load',dict(collections.Counter(c['condition'] for c in all0.values())),seen(t1,time.time()),flush=True)
time.sleep(15); rest('3 min at rest',180)
import subprocess
f=sys.argv[3]+'/'+open(sys.argv[3]+'/.saved').read().strip(); s=open(f).read(); before,_=look(); t2=time.time()
open(f,'w').write(s.replace('className="','data-saved="1" className="',1)); p=pages[-1]
now,_,ok=until(lambda now,_: number(now[p])!=number(before[p]) and current(now,_),180); print('after one save','a new picture' if ok else 'NO NEW PICTURE',seen(t2,time.time()),flush=True); bad+=not ok
time.sleep(15); rest('1 min at rest',60); print('unexpected',bad); sys.exit(bad>0)
P
cd $W/app; f=$(find . -name 'page.tsx' -not -path './node_modules/*' | while read -r p; do r=$(dirname "$p" | sed -E 's#^\./(src/)?app##; s#/\([^/]*\)##g'); [ "${r:-/}" = "$SAVE" ] && echo "$p"; done | head -1); echo "saves $f, $(grep -c 'className="' $f) places"; echo "$f" > .saved; grep -q 'className="' "$f" || exit 6
timeout 600 $D/target/release/dui map . > $OUT/map.json 2> $OUT/map.err </dev/null; echo "map $?"
node node_modules/next/dist/bin/next dev -p 4162 > $OUT/dev.log 2>&1 </dev/null & dev=$!
for i in $(seq 90); do curl -s -m 100 -o /dev/null http://localhost:4162/ && break; sleep 1; done
for p in $PAGES; do curl -s -m 200 -o /dev/null -w "$p %{http_code}\n" http://localhost:4162$p; done
: > $OUT/requests; python3 $W/count.py 4300 4162 $OUT/requests & c=$!; sleep 1
R=$(python3 -c "import json;print(json.load(open('$OUT/map.json'))['output'])"); $D/target/release/dui serve $R --port 4400 --server http://localhost:4300 > $OUT/serve.log 2>&1 </dev/null & s=$!
for k in $(seq 60); do curl -s -o /dev/null http://127.0.0.1:4400/ && break; sleep 1; done
timeout 1300 python3 $W/watch.py http://127.0.0.1:4400 $OUT/requests $W/app $PAGES; r=$?; [ $r = 0 ] || tail -5 $OUT/serve.log; kill $s $c $dev; exit $r
