export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=67108864 NEXT_TELEMETRY_DISABLED=1
D=$PWD; W=$(mktemp -d "$HOME/w.XXXXXX"); trap 'cd "$HOME"; rm -rf "${W:?}"' EXIT; mkdir -p "$OUT"
( git clone -q https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git "$W/nx"; cd "$W/nx"; git checkout -q 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; { if [ -f pnpm-lock.yaml ]; then npx --yes pnpm@10 install --frozen-lockfile --ignore-scripts; else npm ci --ignore-scripts --no-audit --no-fund; fi; } > "$OUT/npm.txt" 2>&1; npx next build > "$OUT/build.txt" 2>&1; echo "app built" ) & A=$!
cd "$D"; cargo build --release --locked -p dui 2>&1 | tail -1; cp target/release/dui "$W/dui-trial"
B=81677d54467acb05fdb32095d7fc506cd1bb19d0; for i in 1 2 3 4 5; do git -c http.version=HTTP/1.1 fetch -q --depth 5 https://github.com/de-novo/dui.git $B && break; sleep 5; done; git checkout -q -f $B
cargo build --release --locked -p dui 2>&1 | tail -1; cp target/release/dui "$W/dui-main"
wait $A; cd "$W/nx"; mkdir -p "$W/m"; HOME=$W/m "$W/dui-main" map . > /dev/null 2>&1; M=$(ls -t "$W"/m/.dui/projects/*/runs/*/source-model.json | head -1)
nproc; grep -m1 'model name' /proc/cpuinfo; cat /proc/loadavg
for r in 1 2 3; do for v in main trial; do for s in 1440x920 390x844; do H=$W/h-$v-$s-$r; mkdir -p "$H"
  HOME=$H "$W/dui-$v" expand "$M" --component next-app-router:/dashboard/default-v1#route --width ${s%x*} --height ${s#*x} --out "$W/o.json" --execute --execute-timeout-ms 60000 > "$W/o.rep" 2> "$W/o.err" || tail -3 "$W/o.err"
  python3 - "$W/o.rep" "$v $s run $r" <<'P'
import json,sys
d=json.JSONDecoder().raw_decode(open(sys.argv[1]).read())[0]; x=d['execution']; e=x.get('evidence')
print('BUDGET',sys.argv[2],x.get('reason') or 'cpuMs per run of the page',e and [r.get('executorCpuMs') for r in e['layoutBridge']['rounds']],'last',e and e['cpuMs'],'elements',e and e['elementCount'],'wallMs',e and round(e['wallMs']))
P
done; done; done
