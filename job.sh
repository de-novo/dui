set -eo pipefail
# Measurement only: writes for each page run when its connection was open, when each word came, and when dui stopped waiting.
python3 - <<'P'
import re
p='adapters/browserless-execute/network/live-connections.mts'; s=open(p).read()
a='  lastWord = wallClockNow();\n'; assert s.count(a)==1
s=s.replace(a,a+'''  const head = typeof said === "string" ? said.slice(0, 4000) : "";
  const kind = /"(?:type|action|event)":"?([\\w-]+)/.exec(head)?.[1] ?? (head ? head.slice(0, 20) : "bytes");
  wordLog.push({ at: lastWord, kind: message ? kind : refusal ? "refused" : "open", size: typeof said === "string" ? said.length : ((said as ArrayBuffer)?.byteLength ?? 0) });
''')
a='let lastWord = 0;\n'; assert s.count(a)==1
s=s.replace(a,a+'export const wordLog: { at: number; kind: string; size: number }[] = [];\n')
open(p,'w').write(s)
p='adapters/browserless-execute/run/opening-words.mts'; s=open(p).read()
s=s.replace('  serverGreets,\n','  serverGreets,\n  wordLog,\n')
s=s.replace('import { followMode }','import { appendFileSync } from "node:fs";\nimport { setTimeout as realPause } from "node:timers/promises";\nimport { window as page } from "../host/sandbox.mjs";\nimport { followMode }',1)
a='    if (!(await serverGreets(waited, batches))) return;\n'; assert s.count(a)==1
s=s.replace(a,'''    if (!(await serverGreets(waited, batches))) {
      const decided = wallClockNow();
      const root: any = (page as any).document;
      const hasTaken = (node: any) => Object.keys(node ?? {}).some((key) => key.startsWith("__reactContainer"));
      const taken = hasTaken(root) || hasTaken(root.body) || [...(root.body?.children ?? [])].some(hasTaken);
      await realPause(1000);
      appendFileSync("/tmp/words.jsonl", `${JSON.stringify({ epoch: Date.now(), url: String((page as any).location.href), stays: followMode, decided, taken, waited, batches, words: wordLog })}\\n`);
      return;
    }
''')
open(p,'w').write(s)
P
git diff > $OUT/measure.patch
cargo build --release --locked -p dui 2>&1 | tail -4; X=$(realpath "${CARGO_TARGET_DIR:-target}/release/dui"); $X --version
N=$(mktemp -d); cd $N; git init -q app; cd app; git fetch -q --depth 1 https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; git checkout -q FETCH_HEAD; npm ci --no-audit --no-fund 2>&1 | tail -2; export NEXT_TELEMETRY_DISABLED=1
trap 'kill $(jobs -p) 2>/dev/null || true; cp /tmp/words.jsonl $OUT/ 2>/dev/null || true' EXIT
node_modules/.bin/next dev -p 4600 > $OUT/server.log 2>&1 & curl -s -o /dev/null --retry 90 --retry-connrefused --retry-delay 1 http://localhost:4600/
cp $X $OUT/dui-words; mkdir -p $N/web; echo x > $N/web/index.html; echo x > $N/web/app.wasm; export DUI_GPUI_WEB_DIR=$N/web
R=$($X map $N/app 2>$OUT/map.log | python3 -c "import json,sys;print(json.load(sys.stdin)['output'])")
$X serve "$R" --port 4601 --server http://localhost:4600 > $OUT/serve.log 2>&1 & curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://127.0.0.1:4601/
cat > $N/drive.mjs <<'E'
import fs from "node:fs"; const V="http://127.0.0.1:4601", nap=ms=>new Promise(r=>setTimeout(r,ms)), g=async q=>(await fetch(V+q)).json(), run=(await g("/archive/runs.json"))[0].key;
let screen=process.argv[2]; const look=async()=>(await g("/api/live?"+new URLSearchParams({run,screen,width:1440,height:920,viewer:"i"}))).screens??[];
let s=await look(); if(!s.length||!s.some(c=>c.screen===screen)){ console.log(s.map(c=>c.screen)); screen=s[0]?.screen??screen; } console.log("open",screen);
const t0=Date.now(); let since=0; while(Date.now()-t0<900000){ s=await look(); const ok=s.length>1&&s.every(c=>c.condition!=="loading"&&c.condition!=="computing"); if(!ok) since=0; else if(!since) since=Date.now(); else if(Date.now()-since>12000) break; await nap(500); }
const rest=Date.now(); const filled=fs.readFileSync("/tmp/words.jsonl","utf8").trim().split("\n").length; console.log("at rest:",since>0,"page runs until then",filled); console.log("cards",s.length,"at rest after",(rest-t0)/1000,"s");
for(const n of s.map(c=>c.screen).filter(x=>x!==screen).slice(0,12)){ screen=n; await look(); await nap(6000); await look(); }
const cfg=process.argv[3]+"/src/config/app-config.ts", old=fs.readFileSync(cfg,"utf8"); for(const t of ["Studio One","Studio Two"]){ fs.writeFileSync(cfg,old.replace("Studio Admin",t)); const T=Date.now(); let q=0; await nap(5000); while(Date.now()-T<240000){ s=await look(); const ok=s.every(c=>c.condition!=="loading"&&c.condition!=="computing"); if(!ok) q=0; else q||=Date.now(); if(q&&Date.now()-q>12000) break; await nap(500); } console.log("save",t,"at rest again",q>0,"after",(Date.now()-T)/1000,"s"); }
const rows=fs.readFileSync("/tmp/words.jsonl","utf8").trim().split("\n").map(l=>JSON.parse(l));
const q=(v,p)=>v.length?Math.round(v.slice().sort((a,b)=>a-b)[Math.min(v.length-1,Math.floor(p*v.length))]):"-", line=(n,v)=>console.log(`  ${n}: n ${v.length}, median ${q(v,.5)}, p90 ${q(v,.9)}, max ${q(v,1)} ms`);
for(const [name,part] of [["while the map fills",rows.slice(0,filled)],["at rest, cards opened",rows.slice(filled)]]){
  const of=part.map(r=>{ const o=r.words.find(w=>w.kind==="open")?.at, m=r.words.filter(w=>w.kind!=="open"&&w.kind!=="refused"); return {...r,o,m,late:m.filter(w=>w.at>r.decided),gap:Math.max(0,...[o,...m.map(w=>w.at)].map((t,i,a)=>i?t-a[i-1]:0))}; }).filter(r=>r.o!==undefined);
  console.log(`== ${name}: ${part.length} page runs, ${of.length} with an open connection, ${of.filter(r=>r.m.length).length} with words`);
  const w=of.filter(r=>r.m.length); line("connection open to first word",w.map(r=>r.m[0].at-r.o)); line("connection open to last word (listened until 1 s after dui stopped waiting)",w.map(r=>r.m.at(-1).at-r.o)); line("longest silence between two of them",w.map(r=>r.gap)); line("connection open to the end of dui's wait",of.map(r=>r.decided-r.o));
  console.log("  React had taken over when dui stopped waiting:",of.filter(r=>r.taken).length,"not:",of.filter(r=>!r.taken).length); console.log("  runs with a word after that:",of.filter(r=>r.late.length).length,"of them not taken over:",of.filter(r=>r.late.length&&!r.taken).length);
  const k={}; for(const r of of) for(const x of r.late) k[x.kind]=(k[x.kind]??0)+1; console.log("  kinds of the late words",JSON.stringify(k)); const e={}; for(const r of of) for(const x of r.m.filter(x=>x.at<=r.decided)) e[x.kind]=(e[x.kind]??0)+1; console.log("  kinds of the words in time",JSON.stringify(e));
  for(const r of of.filter(r=>r.late.length&&!r.taken).slice(0,12)) console.log("   ",r.url,r.stays?"stays open":"loaded once",r.m.map(x=>`${x.kind}@${Math.round(x.at-r.o)}`).join(" "),"stopped@"+Math.round(r.decided-r.o));
}
E
node $N/drive.mjs route:/dashboard/default $N/app | tee $OUT/words.txt
