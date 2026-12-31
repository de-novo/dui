# The compiled rules of a change, its page tests on both documents, and the same calls in Chrome.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 DUI_SKIP_CANVAS=1; bad=0; mkdir -p $OUT/logs; echo "head $(git rev-parse HEAD)"
cat > $HOME/c.mjs <<'T'
import {execFileSync} from 'node:child_process';import fs from 'node:fs';
const page=`<body><script>const out=[];for(const [a,v,c,n] of [["","3","stepUp",1],["","","stepDown",1],["","150","stepUp",2],["step=.1","0.2","stepUp",1],["min=1 max=5 step=2","3","stepUp",4],["min=0","0","stepDown",1],["max=5","9","stepUp",1],["max=5","9","stepDown",1],["step=5 value=3","4","stepUp",1],["step=5","4","stepDown",1],["min=5 max=1","3","stepUp",1],["max=5","9","stepUp",-1],["","3","stepUp",-2]]){document.body.innerHTML="<input type=number "+a+">";const i=document.body.firstChild;i.value=v;try{i[c](n)}catch(e){out.push([a,v,c,n,e.name]);continue}out.push([a,v,c,n,i.value])}
for(const t of ["number step=any","text"]){document.body.innerHTML="<input type="+t+">";try{document.body.firstChild.stepUp();out.push([t,"no error"])}catch(e){out.push([t,e.name])}}
document.body.innerHTML="<form><input name=title value=Notes><input type=file name=picture><input name=picture value=old></form>";const d=new FormData(document.body.firstChild),f=d.get("picture");out.push([[...d.keys()],f.name,f.size,f.type,Math.abs(f.lastModified-Date.now())<5000,d.get("picture")===f,d.getAll("picture").indexOf(f),d.getAll("picture")[1]]);
document.body.textContent=out.map(x=>JSON.stringify(x)).join("\\n")</script>`;
fs.writeFileSync(process.env.HOME+'/c.html',page);
console.log(execFileSync('google-chrome',['--headless=new','--no-sandbox','--dump-dom','file://'+process.env.HOME+'/c.html'],{encoding:'utf8',stdio:['ignore','pipe','ignore'],timeout:60000}).replace(/&quot;/g,'"').split('\n').filter(l=>/^(<body>)?\[/.test(l)).join('\n'));
T
google-chrome --version; node $HOME/c.mjs || bad=1; date +%T
rustup toolchain install 1.100.1 --profile minimal -t wasm32-unknown-unknown > $OUT/logs/tc.log 2>&1 || true
cargo run --locked -p dui-check --example worker-rules -- --write > $OUT/logs/rules.log 2>&1 || { bad=1; tail -5 $OUT/logs/rules.log; }; git status --short | head; git diff > $OUT/rules.patch; ls -l $OUT/rules.patch; date +%T
for v in 0 1; do DUI_RUST_DOM=$v cargo test --locked -p dui-render-browserless --lib --test form_data --test range_input --test month_value > $OUT/logs/t$v.log 2>&1 && echo "tests on $v: pass" || echo "tests on $v: some fail"; grep -hE "FAILED|test result|^error|panicked" $OUT/logs/t$v.log | sort | uniq -c | head -90; date +%T; done; exit $bad
