set -eu
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
mkdir -p check-boxes
cat >check-boxes/index.html <<'HTML'
<!doctype html><style>
body{margin:0;--s:10px;--t:40px}div{width:200px;height:20px}
.a{padding:var(--s)var(--t)}.b{padding:var(--s) var(--t)}
.c{margin:var(--x,10px)var(--y,40px)}.d{margin:var(--x,10px) var(--y,40px)}
.e{border:var(--s)solid red}.f{border:var(--s) solid red}
</style><div class=a></div><div class=b></div><div class=c></div><div class=d></div><div class=e></div><div class=f></div>
HTML
for t in before after;do
if [ "$t" = before ];then git checkout --detach 04e8b3f7727c51921d65f952116eab50e7069fc5;else git checkout --detach 2828051d30ff258a1917a4ef87605af05df85609;fi
cargo build --locked -p dui
bin="$PWD/target/debug/dui"
"$bin" map check-boxes >"$OUT/$t.map"
run=$(jq -er .output "$OUT/$t.map")
for kind in static exec;do
args=()
if [ "$kind" = exec ];then args=(--execute --execute-root "$PWD/check-boxes");fi
"$bin" expand "$run/source-model.json" --screen route:/ --width 1440 --height 920 "${args[@]}" --out "$OUT/$t-$kind.json" >"$OUT/$t-$kind.report"
"$bin" layout-boxes "$OUT/$t-$kind.json" --component 'index.html#document' --width 1440 --height 920 --tree-out "$OUT/$t-$kind.tree" --out "$OUT/$t-$kind.boxes"
jq -c '[.[]|select(.tag=="div")|[.x,.y,.width,.height]]' "$OUT/$t-$kind.boxes"
done
done
