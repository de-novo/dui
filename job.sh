# How often dui opens a page of two public apps whose fonts do not change, before and after one change. Counts, no times.
set +e; set -uo pipefail
BASE=04e8b3f7727c51921d65f952116eab50e7069fc5; D=$PWD W=$HOME/work; mkdir -p $W/bin $W/web; export CARGO_PROFILE_RELEASE_DEBUG=0
npm ci --no-audit --no-fund > $OUT/npm.log 2>&1; npm install --prefix $W/pnpm pnpm@11 > $OUT/pnpm.log 2>&1; export PATH=$W/pnpm/node_modules/.bin:$PATH
get(){ local n=$1; mkdir -p $W/$n; cd $W/$n; git init -q; git fetch -q --depth 1 https://github.com/$2.git $3 && git checkout -q FETCH_HEAD; [ -z "${4:-}" ] || cd $4; if [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci --no-audit --no-fund; fi > $OUT/$n.install 2>&1; echo "$n install $?"; }
(get nsa arhamkhnz/next-shadcn-admin-dashboard 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637) & a=$!; (get store shadcnstore/shadcn-dashboard-landing-template 148234476980e909d85cd857f4e25ad3407c01bc) & b=$!
cd $D; cargo build --release --locked -p dui > $OUT/build-fix.log 2>&1 || { tail -30 $OUT/build-fix.log; exit 5; }; cp target/release/dui $W/bin/dui-fix
git fetch -q --depth 1 origin $BASE && git checkout -q $BASE -- crates && cargo build --release --locked -p dui > $OUT/build-main.log 2>&1 || { tail -30 $OUT/build-main.log; exit 5; }; cp target/release/dui $W/bin/dui-main; cmp $W/bin/dui-main $W/bin/dui-fix && exit 6
wait $a $b; echo "<!doctype html>" > $W/web/index.html; printf '\0asm\1\0\0\0' > $W/web/v.wasm; export DUI_GPUI_WEB_DIR=$W/web NEXT_TELEMETRY_DISABLED=1 BROWSER=none
cat > $W/count.py <<'P'
# count.py PORT SERVER LOG: passes connections on and writes down each request line.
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
# watch.py NAME VIEWER LOG PAGE: shows PAGE until all cards are done, then rests for 3 minutes; the requests of both parts.
import collections,json,sys,time,urllib.parse,urllib.request
name,base,log,page=sys.argv[1:]; get=lambda p: json.load(urllib.request.urlopen(base+p,timeout=120))
run=get('/archive/runs.json')[0]; q=urllib.parse.urlencode({'run':run['key'],'screen':'route:'+page,'width':390,'height':844,'viewer':'count'})
def cards(): return {c['screen']:c for c in get('/api/live?'+q)['screens']}
def wait(done,limit):
    t=time.time(); now={}
    while time.time()-t<limit:
        now=cards()
        if done(now): return now,True
        time.sleep(1)
    return now,False
def seen(a,b):
    rows=[l.split() for l in open(log)]; rows=[r for r in rows if a<=float(r[0])<b]; path=lambda r: r[2].split('?')[0]
    docs=collections.Counter(path(r) for r in rows if '/_next' not in r[2] and '.' not in path(r) and r[3]!='ws')
    return {'documents of the page':docs[page],'documents of all pages':sum(docs.values()),'connections for updates':sum(r[3]=='ws' for r in rows),'all requests':len(rows)}
t0=time.time(); me='route:'+page; now,ok=wait(lambda c:c.get(me,{}).get('condition')=='current',600); print(' ',name,page,'current' if ok else 'NOT CURRENT '+json.dumps(now.get(me))[:300],seen(t0,time.time()))
now,ok=wait(lambda c:all(x['condition'] not in('loading','computing') for x in c.values()),1200); time.sleep(20); t1=time.time(); first=cards()
print('   all cards done' if ok else '   NOT ALL DONE',dict(collections.Counter(c['condition'] for c in first.values())),seen(t0,t1))
while time.time()-t1<180: now=cards(); time.sleep(5)
n=now[me].get('picture') or {}; m=urllib.request.urlopen(f"{base}/api/live/model?number={n.get('number')}").read().decode(); import re
print('   3 min at rest',seen(t1,time.time()),'same picture',n.get('number')==(first[me].get('picture') or {}).get('number'),now[me]['condition'],'| font files in the picture',len(set(re.findall(r'asset-[0-9a-f]{64}\.woff2',m))))
P
round(){ local app=$1; shift; local v p i=0 P; cd $W/$app; rm -rf .next
 for v in main fix; do mkdir -p $W/h-$v-$app; HOME=$W/h-$v-$app timeout 900 $W/bin/dui-$v map . > $OUT/$app.$v.map 2> $OUT/$app.$v.maperr </dev/null; echo "$app map $v $?"; done
 node node_modules/next/dist/bin/next dev -p 4162 > $OUT/$app.dev.log 2>&1 </dev/null & local dev=$!
 for i in $(seq 90); do curl -s -m 100 -o /dev/null http://localhost:4162/ && break; sleep 1; done
 for p in "$@"; do curl -s -m 200 -o /dev/null -w "$p %{http_code}\n" http://localhost:4162$p; done
 i=0; for vp in "fix 1" "main 1" "fix 1" "fix 1" "main 1" "main 2" "fix 2"; do v=${vp% *}; p=$1; [ ${vp#* } = 1 ] || p=$2; i=$((i+1)); P=$((4300+i)); [ $i -ne 1 ] || echo "(the first round only builds the pages)"
  rm -rf $W/home; cp -a $W/h-$v-$app $W/home; L=$OUT/$app.$i.$v.requests; : > $L; python3 $W/count.py $P 4162 $L & local c=$!; sleep 1
  R=$(python3 -c "import json;print(json.load(open('$OUT/$app.$v.map'))['output'])"); R=$W/home${R#$W/h-$v-$app}
  HOME=$W/home $W/bin/dui-$v serve $R --port $((P+100)) --server http://localhost:$P > $OUT/$app.$i.$v.serve 2>&1 </dev/null & local s=$!
  for k in $(seq 60); do curl -s -o /dev/null http://127.0.0.1:$((P+100))/ && break; sleep 1; done
  python3 $W/watch.py "$app $v" http://127.0.0.1:$((P+100)) $L $p || tail -3 $OUT/$app.$i.$v.serve; kill $s $c; wait $s $c 2>/dev/null; done; kill $dev; wait $dev 2>/dev/null; }
round store /settings/account /settings/profile
echo done; exit 0
