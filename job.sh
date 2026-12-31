URL=https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git; REV=9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; BUILD="npx next build"
# Every screen of one app at two sizes, main against this commit: styles, sizes and pictures.
command -v magick > /dev/null || command -v compare > /dev/null || sudo apt-get install -y -q imagemagick > /dev/null
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=67108864 NEXT_TELEMETRY_DISABLED=1 CARGO_PROFILE_DEV_DEBUG=0
MAIN=08a7ffe10b5be0e2ef5dd13527f2ad9624f1dfaa; D=$PWD; S=f9fd412eef62c80b0431c922308baa90c67f5b20; W=$(mktemp -d "$HOME/w.XXXXXX"); trap 'cd "$HOME"; rm -rf "${W:?}"' EXIT
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers > /dev/null
( git clone -q "$URL" "$W/app"; cd "$W/app"; git checkout -q "$REV"
  { if [ -f pnpm-lock.yaml ]; then npx --yes pnpm@10 install --frozen-lockfile --ignore-scripts; else npm ci --ignore-scripts --no-audit --no-fund; fi; } > "$OUT/npm.txt" 2>&1
  $BUILD > "$OUT/build.txt" 2>&1 && echo "app built" || { echo "app failed"; tail -5 "$OUT/npm.txt" "$OUT/build.txt"; } ) & A=$!
for i in 1 2 3 4 5; do git -c http.version=HTTP/1.1 fetch -q --depth 5 https://github.com/de-novo/dui.git $MAIN $S && break; sleep 5; done
for v in "after $S" "before $MAIN"; do set -- $v; git checkout -q -f "$2"; cargo build --release --locked -p dui 2>&1 | tail -1; cp target/release/dui "$W/dui-$1"
  cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir "$W/draw" --bin draw-models 2>&1 | tail -1; cp "$W/draw/debug/draw-models" "$W/draw-$1"; done
wait $A; cd "$W/app"; mkdir -p "$W/m"; HOME=$W/m timeout 900 "$W/dui-before" map . > "$OUT/map.txt" 2>&1 || tail -5 "$OUT/map.txt"
M=$(ls -t "$W"/m/.dui/projects/*/runs/*/source-model.json | head -1)
python3 - "$M" > "$W/screens" <<'P'
import json,sys
for s in json.load(open(sys.argv[1])).get('screens',[]): print(s['component'])
P
sort -u -o "$W/screens" "$W/screens"; echo "screens $(wc -l < "$W/screens")"
one() { # version component size
  n=$(echo "$2" | sed 's/#route$//; s/^[^:]*://' | tr -c 'A-Za-z0-9\n' _)-$3; H=$W/h-$1-$n; mkdir -p "$H"
  HOME=$H timeout 600 "$W/dui-$1" expand "$M" --component "$2" --width ${3%x*} --height ${3#*x} --out "$W/$n-$1.json" --execute > "$W/$n-$1.rep" 2> "$W/$n-$1.err" && printf '%s\t%s\t%s\t%s\n' "$W/$n-$1.json" "$OUT/$n-$1.png" ${3%x*} ${3#*x} > "$W/$n-$1.line" || { echo "expand $n $1 failed: $(tail -c 200 "$W/$n-$1.err")"; }
  echo "$n" >> "$W/names"; rm -rf "$H"
}
export -f one; export W OUT M
while read -r c; do for s in 1440x920 390x844; do for v in before after; do echo "$v $c $s"; done; done; done < "$W/screens" | xargs -P3 -L1 bash -c 'one "$@"' _
cd "$(dirname "$M")"; for v in before after; do cat "$W"/*-$v.line > "$W/list"; timeout 1500 "$W/draw-$v" "$W/list" > "$OUT/draw-$v.txt" 2>&1 || tail -3 "$OUT/draw-$v.txt"; done
sort -u "$W/names" | while read -r n; do python3 - "$W" "$n" <<'P'
import json,sys,collections
W,n=sys.argv[1:]
def load(v):
    out={}
    def walk(x):
        if isinstance(x,dict):
            if x.get('tag') and x.get('id'): out[x['id'].split('route')[-1]]={s['property']:json.dumps(s['value'],sort_keys=True).replace(f'h-{v}-','h-') for s in x.get('style',[])}
            for y in x.values(): walk(y)
        elif isinstance(x,list):
            for y in x: walk(y)
    t=open(f'{W}/{n}-{v}.json').read(); walk(json.loads(t)); return out,t.count('query container content-box')
def ex(v):
    x=json.JSONDecoder().raw_decode(open(f'{W}/{n}-{v}.rep').read())[0].get('execution') or {}; e=x.get('evidence') or {}
    r=e.get('layoutBridge',{}).get('rounds',[])
    return x.get('status'),(x.get('reason') or '')[:60],[q.get('executorCpuMs') for q in r],[q.get('containerQueryRounds') for q in r]
try:
    (a,ua),(b,ub)=load('before'),load('after')
    c=collections.Counter(); known=0
    for k in a.keys()|b.keys():
        p,q=a.get(k),b.get(k)
        if p is None or q is None: c['element only in one']+=1; continue
        for f in p.keys()|q.keys():
            if p.get(f)!=q.get(f): c[f]+=1; known+='nresolved' not in p.get(f,'')
    print('PAGE',n,'elements',len(a),len(b),'undecided',ua,ub,'changed',sum(c.values()),'of these decided before',known,dict(c.most_common(6)),ex('before'),ex('after'),flush=True)
except Exception as e: print('PAGE',n,'NO PAIR',repr(e)[:200],flush=True)
P
  echo "PICTURE $n $(compare -metric AE "$OUT/$n-before.png" "$OUT/$n-after.png" null: 2>&1 | head -c 80)"; cmp -s "$OUT/$n-before.png" "$OUT/$n-after.png" && rm -f "$OUT/$n-before.png" "$OUT/$n-after.png"*; done
