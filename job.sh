# Counts which values the models of the public showcase apps contain.
export DUI_SKIP_CANVAS=1 NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false
set -e
npm install -g pnpm@10 >/dev/null; npm ci >/dev/null
fc-list :lang=ko family | grep -q . || { sudo apt-get update -qq; sudo apt-get install -y --no-install-recommends fonts-noto-cjk >/dev/null; }
rustup target add wasm32-unknown-unknown
D=$(mktemp -d); curl -fsSL --retry 3 https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz -o $D/t.tgz
echo "26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  $D/t.tgz" | sha256sum -c -; tar -xzf $D/t.tgz -C $D trunk; export PATH=$D:$PATH
unset ANDROID_HOME ANDROID_SDK_ROOT; export DUI_CHROMIUM="$(command -v google-chrome)"
cargo build --release --locked 2>&1 | tail -1
export DUI_REMOTE_CACHE=$(mktemp -d)
cargo run --release --locked -p dui-built-css --example prepare_pages_images 2>&1 | tail -1
set +e
npm run build:pages-demo > $OUT/demo.log 2>&1; demo=$?; tail -5 $OUT/demo.log; echo "demo exit $demo"
cat > $HOME/count.py <<'T'
import json,sys,os,collections as C
out={}
def seen(v,acc):
    if isinstance(v,dict):
        if isinstance(v.get('style'),list):
            for s in v['style']:
                val=s.get('value') if isinstance(s,dict) else None
                if isinstance(val,dict):
                    k=val.get('kind') or val.get('type'); d=val.get('unit') or (val.get('value') if k in('keyword','number') and isinstance(val.get('value'),str) else '') or ''
                    if k=='unresolved': d=str(val.get('reason'))[:300]
                    acc[(str(s.get('property')),str(k),str(d))]+=1
        for u in v.get('unresolvedStyle') or []:
            if isinstance(u,dict): acc[(str(u.get('property') or u.get('cssProperty')),'unresolvedStyle',str(u.get('reason'))[:300])]+=1
        for u in v.get('unmodeledStyle') or []:
            if isinstance(u,dict): acc[(str(u.get('property') or u.get('cssProperty')),'unmodeledStyle',str(u.get('value') or u.get('reason') or '')[:120])]+=1
        for b in v.values(): seen(b,acc)
    elif isinstance(v,list):
        for b in v: seen(b,acc)
for root,_,files in os.walk(sys.argv[1]):
    for f in files:
        if f.startswith('expanded-model') and f.endswith('.json'):
            p=os.path.join(root,f)
            try: m=json.load(open(p))
            except Exception as e: print('unreadable',p,e); continue
            acc=C.Counter(); seen(m,acc); out[os.path.relpath(p,sys.argv[1])]={'screens':len(m.get('screens') or []),'values':[[*k,n] for k,n in acc.items()]}
json.dump(out,open(sys.argv[2],'w')); print(len(out),'models',{k:v['screens'] for k,v in out.items()})
T
python3 -I $HOME/count.py site/demo $OUT/values.json || exit 1
[ -s $OUT/values.json ] && [ "$(stat -c%s $OUT/values.json)" -gt 1000 ]
