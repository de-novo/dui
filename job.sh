# The tests of the layout reads, then the unanswered reads of five settings pages of a public app with what the highlight of the menu gets. No times.
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0; mkdir -p $OUT; set +e
cargo test --locked -q -p dui-layout-reads > $OUT/reads.log 2>&1; t=$?; echo "reads exit $t"; grep -E "^test result|FAILED|^error" -A6 $OUT/reads.log | head -60
cargo clippy --locked -q -p dui-layout-reads --all-targets -- -D warnings > $OUT/clippy.log 2>&1; c=$?; echo "clippy exit $c"; [ $c = 0 ] || tail -40 $OUT/clippy.log
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_DEBUG=0; mkdir -p $OUT; set +e; W=$HOME/trial; mkdir -p $W/web; echo x > $W/web/index.html; echo x > $W/web/x.wasm; export DUI_GPUI_WEB_DIR=$W/web NEXT_TELEMETRY_DISABLED=1 BROWSER=none
(cargo build --release --locked -q -p dui > $OUT/build.log 2>&1; echo $? > $W/built) &
(npm install --prefix $W/pnpm pnpm@11 > $OUT/pnpm.log 2>&1; export PATH=$W/pnpm/node_modules/.bin:$PATH
mkdir -p $W/store; cd $W/store; git init -q; git fetch -q --depth 1 https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc && git checkout -q FETCH_HEAD; if [ -f pnpm-lock.yaml ]; then pnpm install --frozen-lockfile; else npm ci --no-audit --no-fund; fi > $OUT/store.install 2>&1; echo "install $?")
wait; [ "$(cat $W/built)" = 0 ] || { tail -20 $OUT/build.log; exit 1; }
cp target/release/dui $W/dui; cd $W/store; D=$W/dui
node_modules/.bin/next dev -p 5494 -H localhost > $OUT/dev.log 2>&1 < /dev/null & S=$!
curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://localhost:5494/settings/profile
o=$($D map . 2> $OUT/map.err | python3 -c "import json,sys;print(json.load(sys.stdin)['output'])")
cat > $W/chrome.py <<'P'
import base64,json,os,socket,struct,subprocess as sp,sys,time,urllib.request as rq
p=sp.Popen(['google-chrome','--headless=new','--no-sandbox','--remote-debugging-port=9377','--user-data-dir='+sys.argv[1],'--window-size=1440,920','--no-first-run','about:blank'],stdout=sp.DEVNULL,stderr=sp.DEVNULL)
for _ in range(100):
    try: l=json.loads(rq.urlopen('http://127.0.0.1:9377/json/list').read()); break
    except OSError: time.sleep(.2)
path=[x for x in l if x['type']=='page'][0]['webSocketDebuggerUrl'].split('9377',1)[1]
s=socket.create_connection(('127.0.0.1',9377)); s.sendall(f'GET {path} HTTP/1.1\r\nHost: 127.0.0.1:9377\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {base64.b64encode(os.urandom(16)).decode()}\r\nSec-WebSocket-Version: 13\r\n\r\n'.encode()); f=s.makefile('rb')
while f.readline().strip(): pass
n=0
def call(m,**k):
    global n; n+=1; d=json.dumps(dict(id=n,method=m,params=k)).encode(); L=len(d); k4=os.urandom(4)
    s.sendall(bytes([0x81])+(bytes([0x80|L]) if L<126 else bytes([0xfe])+struct.pack('>H',L))+k4+bytes(b^k4[i%4] for i,b in enumerate(d))); buf=b''
    while True:
        h=f.read(2); L=h[1]&127
        if L==126: L=struct.unpack('>H',f.read(2))[0]
        elif L==127: L=struct.unpack('>Q',f.read(8))[0]
        buf+=f.read(L)
        if h[0]&128:
            r=json.loads(buf); buf=b''
            if r.get('id')==n: return r
call('Emulation.setDeviceMetricsOverride',width=1440,height=920,deviceScaleFactor=1,mobile=False)
JS='''JSON.stringify([...document.querySelectorAll('nav[aria-label="Settings sections"], nav[aria-label="Settings sections"] a[aria-current="page"], nav[aria-label="Settings sections"] > :first-child')].map(e=>{const r=e.getBoundingClientRect();return [e.tagName,e.className.slice(0,90),e.offsetTop,e.offsetHeight,r.x,r.y,r.width,r.height]}))'''
for r in 'profile account appearance notifications connections'.split():
    call('Page.navigate',url='http://localhost:5494/settings/'+r); time.sleep(8); print(r,call('Runtime.evaluate',expression=JS)['result']['result'].get('value'))
p.terminate()
P
for r in profile account appearance notifications connections; do
$D expand $o/source-model.json --screen route:/settings/$r --width 1440 --height 920 --execute --server http://localhost:5494 --out $OUT/$r.model.json --execution-report $OUT/$r.report.json > $OUT/$r.out 2> $OUT/$r.err; echo "$r exit $?"
done
python3 $W/chrome.py $W/chrome; kill $S
cat > $W/why.py <<'P'
import json,sys,collections
r=json.load(open(sys.argv[1])); x=r['layoutBridge']['rounds'][-1]; ev=x.get('unresolvedMeasurementEvidence') or []
print('rounds',len(r['layoutBridge']['rounds']),'evidence',len(ev))
for k,v in collections.Counter(q[:200] for e in ev for q in e['reasons']).most_common(8): print('  ',v,k)
for e in ev:
    if 'nav' in e['xpath'].split('/')[-1] or '/nav' in e['xpath'][-40:]: print('  ',e['xpath'][-90:],[q[:200] for q in e['reasons']],json.dumps(e.get('blockingBoxes'))[:600])
P
for r in profile account appearance notifications connections; do echo "== $r"; python3 $W/why.py $OUT/$r.report.json; done
cat > $W/menu.py <<'P'
import json,sys
def walk(o):
    if isinstance(o,dict):
        x=((o.get('props') or {}).get('data-dui-execution-xpath') or {}).get('value','') if isinstance(o.get('props'),dict) else ''
        if x.endswith('/nav[1]/span[1]') : print('  highlight',(o['props'].get('style') or {}),[(s['property'],s['value']) for s in o.get('style',[]) if s['property'] in('top','height','opacity')])
        for v in o.values(): walk(v)
    elif isinstance(o,list):
        for v in o: walk(v)
walk(json.load(open(sys.argv[1]))['components'])
P
for r in profile account appearance notifications connections; do echo "== $r"; python3 $W/menu.py $OUT/$r.model.json; done
[ $t = 0 ] && [ $c = 0 ]
