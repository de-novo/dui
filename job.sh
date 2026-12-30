# A page with KaTeX and one with plain MathML, before and after formula layout is retired, and a map saved before it.
R=$PWD; W=$HOME/w; mkdir -p $W $OUT/logs
(set -e; mkdir -p $W/k; cd $W/k; npm pack --silent katex@0.19.1; tar xzf katex-0.19.1.tgz; cd package; npm install --omit=dev --ignore-scripts --no-audit --no-fund) > $OUT/logs/katex.log 2>&1; K=$W/k/package; export W K
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libegl1 libgl1-mesa-dri fonts-liberation psmisc > $OUT/logs/apt.log 2>&1
b(){ cargo build --release --locked -p dui --bin dui && cargo build --release --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target --bin draw-models && cp target/release/dui $W/dui-$1 && cp adapters/render-gpui/target/release/draw-models $W/draw-$1; }
git rev-parse HEAD; b new > $OUT/logs/build-new.log 2>&1 || { tail -n 30 $OUT/logs/build-new.log; exit 1; }
git checkout -q -f 25d12a21e9da425853418a2bae209e7620eccf99; git rev-parse HEAD; b old > $OUT/logs/build-old.log 2>&1 || { tail -n 30 $OUT/logs/build-old.log; exit 1; }
cat > $W/gen.cjs <<'GEN_END'
const k=require(process.argv[2]);const fs=require('fs');
const f=['x=\\frac{-b\\pm\\sqrt{b^2-4ac}}{2a}','\\sum_{i=0}^{n} i^2=\\int_0^1 f(x)\\,dx'];
const head=t=>`<!doctype html>\n<html lang="en"><head><meta charset="utf-8"><title>${t}</title><link rel="stylesheet" href="katex.min.css"></head><body style="margin:24px;font-family:sans-serif">\n<h1>${t}</h1>\n`;
const d=process.argv[3];
fs.writeFileSync(d+'/index.html',head('KaTeX')+'<p><a href="mathml.html">MathML</a></p>\n'+f.map(x=>`<p>Text ${k.renderToString(x)} text</p>\n${k.renderToString(x,{displayMode:true})}\n`).join('')+'</body></html>\n');
fs.writeFileSync(d+'/mathml.html',head('MathML')+f.map(x=>`<p>Text ${k.renderToString(x,{output:'mathml'})} text</p>\n`).join('')+'<p style="display:math;font-size:math;text-transform:math-auto;math-style:compact">Words</p></body></html>\n');
GEN_END
cat > $W/run.sh <<'RUN_END'
# W: folder with dui-old dui-new draw-old draw-new gen.cjs, K: katex package. Maps a page with KaTeX and one with
# plain MathML with both programs, draws each, and draws the map of the old program with the new one.
set +e; cd $W; mkdir -p page res; cp -R $K/dist/katex.min.css $K/dist/fonts page/; node gen.cjs $K page
echo '{"name":"formula-page","version":"1.0.0","private":true}' > page/package.json
for v in old new; do mkdir -p home-$v; (cd page; HOME=$W/home-$v $W/dui-$v map . > $W/res/map-$v.json 2> $W/res/map-$v.err); echo "$v map $?"
 r=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' res/map-$v.json); echo $r > run-$v; ls $r | grep -v '^asset-' ; done
split(){ python3 -I - "$1" "$2" <<'P'
import json,sys
d=json.load(open(sys.argv[1])); s=d.get('screens') or d
print(sys.argv[2], [ (x.get('id') or x.get('route') or x.get('screen')) for x in s] if isinstance(s,list) else list(d)[:20])
P
}
split $(cat run-old)/expanded-model.json old; split $(cat run-new)/expanded-model.json new
one(){ # NAME DUI MODEL COMPONENT WIDTH HEIGHT
 HOME=$W/home-new $W/$2 expand $3 --component $4 --width $5 --height $6 --out $W/res/$1.model.json > $W/res/$1.log 2>&1; echo "$1 expand $?"; }
S='1440 920
390 844'
for p in index:katex mathml:mathml; do while read x y; do c="${p%:*}.html#document" n=${p#*:}-$x
 one $n-old dui-old $(cat run-old)/source-model.json $c $x $y; one $n-new dui-new $(cat run-new)/source-model.json $c $x $y
 one $n-saved dui-new $(cat run-old)/source-model.json $c $x $y
 for v in old new saved; do d=draw-new; [ $v = old ] && d=draw-old; printf "$W/res/$n-$v.model.json\t$W/res/$n-$v.png\t$x\t$y\n" >> $d.txt; done
 printf "$W/res/$n-old.model.json\t$W/res/$n-oldmodel.png\t$x\t$y\n" >> draw-new.txt
done <<< "$S"; done
for v in old new; do (cd $W; ./draw-$v draw-$v.txt > res/draw-$v.log 2>&1); echo "draw $v $?"; done
for n in katex-1440 katex-390 mathml-1440 mathml-390; do for v in new saved oldmodel; do cmp -s res/$n-old.png res/$n-$v.png && echo "RESULT $n old = $v" || echo "RESULT $n old differs from $v"; done
 cmp -s res/$n-new.png res/$n-saved.png && echo "RESULT $n new = saved" || echo "RESULT $n new differs from saved"; done
for v in old new saved oldmodel; do echo "reports $v"; python3 -I - res/mathml-1440-$v.png.json <<'P'
import json,sys
d=json.load(open(sys.argv[1])); out=[]
def w(x):
    if isinstance(x,dict):
        if 'reason' in x: out.append(f"{x.get('property')}={x.get('text')}: {x['reason']}")
        for v in x.values(): w(v)
    elif isinstance(x,list):
        for v in x: w(v)
w(d)
for l in sorted(set(out)): print('  ',l)
P
done
# The saved map in the viewer of the new program.
mkdir -p web; echo v > web/index.html; : > web/v.wasm
HOME=$W/home-new DUI_GPUI_WEB_DIR=$W/web setsid $W/dui-new serve "$(cat run-old)" --port 5987 > res/serve.log 2>&1 < /dev/null & S1=$!
curl -s -o /dev/null --retry 30 --retry-connrefused --retry-delay 1 http://127.0.0.1:5987/; echo "saved map served: $(curl -s http://127.0.0.1:5987/archive/runs.json | head -c 400)"; kill -- -$S1; true
RUN_END
bash $W/run.sh; cd $W
for p in index:katex mathml:mathml; do for s in 1440,920 390,844; do google-chrome --headless=new --no-sandbox --hide-scrollbars --allow-file-access-from-files --window-size=$s --screenshot=$W/res/${p#*:}-${s%,*}-chrome.png file://$W/page/${p%:*}.html > /dev/null 2>&1; done; done
cp -R res $OUT/res; cp -R page $OUT/page; true
