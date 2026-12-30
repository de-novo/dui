set -exo pipefail
npm ci --ignore-scripts >/dev/null 2>&1 || npm ci >/dev/null
npm ci --prefix adapters/render-web >/dev/null 2>&1 || true
cp rules/render/web.json /tmp/web.json; cp rules/render/gpui.json /tmp/gpui.json
code=0
npm run check:style > "$OUT/style.txt" 2>&1 || { code=1; tail -30 "$OUT/style.txt"; }
npm --prefix adapters/render-web run generate 2>&1 | tee "$OUT/generate.txt" | tail -5
cargo run --locked -q -p dui-check -- column --write 2>&1 | tee "$OUT/column.txt" || { code=1; echo "column failed"; }
cargo run --locked -q -p dui-check -- column-docs 2>&1 | tee "$OUT/docs.txt" || { code=1; echo "docs failed"; }
cargo run --locked -q -p dui-check -- matrix || echo "matrix failed" | tee "$OUT/matrix.txt"
git diff --binary > "$OUT/generated.patch"
python3 - <<'P' | tee "$OUT/compare.txt"
import json,collections
for n in ('web','gpui'):
    a=json.load(open(f'/tmp/{n}.json'))['cells']; b=json.load(open(f'rules/render/{n}.json'))['cells']
    c=lambda r:dict(collections.Counter((x['status'],x.get('reason')) for x in r).items())
    print(n,len(a),len(b),'same counts',c(a)==c(b),c(b))
    keys=collections.Counter(k for x,y in zip(a,b) for k in set(x)|set(y) if x.get(k)!=y.get(k)); print(' differing keys',dict(keys))
    m=collections.Counter(x.get('mapping') for x in b); print(' mappings',len(m),m.most_common(3))
    print(' mapping without fixture',sum('mapping' in x and 'fixture' not in x for x in b),'fixture without mapping',sum('fixture' in x and 'mapping' not in x for x in b))
P
git diff --stat | tee "$OUT/stat.txt" | tail -15
cargo clippy --locked --manifest-path adapters/render-web/model-validator/Cargo.toml --all-targets -- -D warnings || code=1
cargo test --locked --manifest-path adapters/render-web/model-validator/Cargo.toml 2>&1 | tee "$OUT/validator.txt" | grep "^test " || code=1
grep -q "test result: ok" "$OUT/validator.txt" && ! grep -q FAILED "$OUT/validator.txt" || code=1
cargo test --locked -p dui-check --lib --bins 2>&1 | tee "$OUT/check.txt" | tail -4
grep -q FAILED "$OUT/check.txt" && code=1
exit $code
