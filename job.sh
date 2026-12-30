# Tests of the private path rule, with and without it, and one search of the public demo with it.
set -uo pipefail; set +e
S=tools/check/examples/showcase/pages; T="cargo test --quiet --release --locked -p dui-check --example showcase --"
D=$HOME/published/archive; mkdir -p $D
python3 -I - $D <<'P' >$OUT/published.txt 2>&1 &
import json,os,sys,urllib.request,concurrent.futures as f
B="https://dui.sh/demo/archive/"; D=sys.argv[1]
def get(p):
    try:
        r=urllib.request.Request(B+p,headers={"User-Agent":"Mozilla/5.0"}); b=urllib.request.urlopen(r,timeout=120).read(); json.loads(b)
    except Exception as e: return p,None,str(e)[:60]
    os.makedirs(os.path.dirname(os.path.join(D,p)) or D,exist_ok=True); open(os.path.join(D,p),"wb").write(b); return p,json.loads(b) if len(b)<9e7 else 1,len(b)
_,runs,_=get("runs.json"); todo=[]
for r in runs:
    for n in ["graph","capture","audit","overview","source-model","comparison"]: todo.append(r["key"]+"/"+n+".json")
seen=set(todo); ok=miss=0
def refs(v,k,out):
    if isinstance(v,dict):
        for a,b in v.items():
            if isinstance(b,str) and b.endswith(".json") and "odel" in a and "/" not in b: out.add(k+"/"+b)
            else: refs(b,k,out)
    elif isinstance(v,list):
        for b in v: refs(b,k,out)
with f.ThreadPoolExecutor(4) as ex:
    more=set()
    for p,v,i in ex.map(get,todo):
        if v is None: miss+=1; print("no",p,i); continue
        ok+=1
        if p.endswith(("graph.json","capture.json")): refs(v,p.split("/")[0],more)
    more-=seen
    for p,v,i in ex.map(get,sorted(more)):
        ok+=v is not None; print(p,i)
print("runs",len(runs),"files",ok)
P
cargo fmt --all --check; echo "format $?"
cat >> $S/tests/private.rs <<'R'

#[test]
#[ignore]
fn scan_folders() -> Result {
    for dir in std::env::var("SCAN")?.split(':') {
        let (mut n, mut bytes, mut bad, mut ms) = (0, 0, 0, 0);
        let mut todo = vec![std::path::PathBuf::from(dir)];
        while let Some(at) = todo.pop() {
            for e in fs::read_dir(at)? {
                let p = e?.path();
                if p.is_dir() { todo.push(p); continue; }
                if p.extension().is_none_or(|x| x != "json") { continue; }
                let v: Value = crate::files::json(&p)?;
                n += 1; bytes += p.metadata()?.len();
                let t = std::time::Instant::now();
                if let Err(e) = projection::check_file(&p.strip_prefix(dir)?.display().to_string(), &v, &projection::roots()?) { bad += 1; println!("HIT {e}"); }
                ms += t.elapsed().as_millis();
            }
        }
        println!("SCAN {} files {n} MB {} refused {bad} check ms {ms}", dir.rsplit('/').nth(1).unwrap_or(""), bytes / 1_000_000);
    }
    Ok(())
}
R
$T 2>&1 | tail -40; t=${PIPESTATUS[0]}; echo "tests $t"; wait; tail -1 $OUT/published.txt
SCAN=$D $T --ignored --nocapture --exact pages::tests::private::scan_folders 2>&1 | tail -20
cp $(ls -t target/release/examples/showcase-* | grep -v '\.d$' | head -1) $OUT/showcase-tests
echo "== without the rule"; sed -i 's/        self.likely.is_match(text)/        false \&\& self.likely.is_match(text)/' $S/private.rs; git diff --stat
$T private --nocapture 2>&1 | grep -E "^test |FAILED|passed|failed|panicked"
exit $t
