# Pages that have both a date in a text-only shadow tree and the toolbar of a development server: the word of the card with main and with this head.
set +e
export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_TERM_COLOR=never npm_config_fund=false npm_config_audit=false NEXT_TELEMETRY_DISABLED=1 ASTRO_TELEMETRY_DISABLED=1 DUI_SKIP_CANVAS=1 BROWSER=none COREPACK_ENABLE_STRICT=0
R=$PWD W=$HOME/w; mkdir -p $W/web $OUT/logs; code=0; echo v > $W/web/index.html; : > $W/web/v.wasm; head=$(git rev-parse HEAD); echo "head $head"
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers libegl1 libgl1-mesa-dri fonts-liberation > $OUT/logs/apt.log 2>&1
echo Y29uc3QgW3BvcnQsdyxoLG91dCwuLi5vbmx5XT1wcm9jZXNzLmFyZ3Yuc2xpY2UoMiksZnM9cmVxdWlyZSgnZnMnKTtjb25zdCBiPSdodHRwOi8vMTI3LjAuMC4xOicrcG9ydCx0MD1EYXRlLm5vdygpOwpjb25zdCBqcz1hc3luYyh1LG1zPTQ1MDAwKT0+KGF3YWl0IGZldGNoKHUse3NpZ25hbDpBYm9ydFNpZ25hbC50aW1lb3V0KG1zKX0pKS5qc29uKCk7CmNvbnN0IHVybD0oa2V5LHNjcmVlbixzaW5jZSk9Pntjb25zdCB1PW5ldyBVUkwoYisnL2FwaS9saXZlJyk7Zm9yKGNvbnN0IFtrLHZdIG9mIE9iamVjdC5lbnRyaWVzKHtydW46a2V5LHNjcmVlbix3aWR0aDp3LGhlaWdodDpoLHZpZXdlcjonbScsLi4uKHNpbmNlIT09dW5kZWZpbmVkJiZ7c2luY2V9KX0pKXUuc2VhcmNoUGFyYW1zLnNldChrLHYpO3JldHVybiB1fTsKKGFzeW5jKCk9Pntjb25zdCBrZXk9KGF3YWl0IGpzKGIrJy9hcmNoaXZlL3J1bnMuanNvbicpKVswXS5rZXk7bGV0IGxpc3Q9b25seTsKaWYoIWxpc3QubGVuZ3RoKXtjb25zdCBkPWF3YWl0IGpzKHVybChrZXksJ3JvdXRlOi8nKSk7bGlzdD0oZC5zY3JlZW5zfHxbXSkubWFwKHM9PnMuc2NyZWVuKX0KY29uc29sZS5sb2coJ3NjcmVlbnMnLGxpc3QubGVuZ3RoKTtjb25zdCBkb25lPXt9Owpmb3IoY29uc3Qgc2NyZWVuIG9mIGxpc3Qpe2xldCBzaW5jZSxsYXN0LHQ9RGF0ZS5ub3coKTt3aGlsZShEYXRlLm5vdygpLXQ8KCtwcm9jZXNzLmVudi5FQUNIfHw2MDAwMCkpe2xldCBkO3RyeXtkPWF3YWl0IGpzKHVybChrZXksc2NyZWVuLHNpbmNlKSl9Y2F0Y2goZSl7bGFzdD17Y29uZGl0aW9uOidubyBhbnN3ZXIgJytlfTtjb250aW51ZX0KIHNpbmNlPWQucmV2aXNpb247bGFzdD0oZC5zY3JlZW5zfHxbXSkuZmluZChzPT5zLnNjcmVlbj09PXNjcmVlbil8fGxhc3Q7aWYobGFzdCYmWydjdXJyZW50JywnaW5jb21wbGV0ZScsJ2ZhaWxlZCcsJ3VuYnVpbHQnLCdzaWxlbnQnXS5pbmNsdWRlcyhsYXN0LmNvbmRpdGlvbikpYnJlYWt9CiBjb25zdCBmPXNjcmVlbi5yZXBsYWNlKC9bXlx3LV0rL2csJ18nKTtpZihsYXN0Py5waWN0dXJlKWZzLndyaXRlRmlsZVN5bmMoYCR7b3V0fS8ke2Z9Lm1vZGVsLmpzb25gLEJ1ZmZlci5mcm9tKGF3YWl0IChhd2FpdCBmZXRjaChiKycvYXBpL2xpdmUvbW9kZWw/bnVtYmVyPScrbGFzdC5waWN0dXJlLm51bWJlcikpLmFycmF5QnVmZmVyKCkpKTsKIGlmKGxhc3Q/LnBpY3R1cmUpe2NvbnN0IHRleHQ9ZnMucmVhZEZpbGVTeW5jKGAke291dH0vJHtmfS5tb2RlbC5qc29uYCwndXRmOCcpO2Zvcihjb25zdCBuYW1lIG9mIG5ldyBTZXQodGV4dC5tYXRjaCgvYXNzZXQtWzAtOWEtZl17NjR9XC5cdysvZyl8fFtdKSl7aWYoZnMuZXhpc3RzU3luYyhvdXQrJy8nK25hbWUpKWNvbnRpbnVlOwogIGZvcihsZXQgbj0wO248MztuKyspe3RyeXtjb25zdCBhPWF3YWl0IGZldGNoKGIrJy9hcmNoaXZlLycrbmFtZSx7c2lnbmFsOkFib3J0U2lnbmFsLnRpbWVvdXQoMzAwMDApfSk7aWYoYS5vayl7ZnMud3JpdGVGaWxlU3luYyhvdXQrJy8nK25hbWUsQnVmZmVyLmZyb20oYXdhaXQgYS5hcnJheUJ1ZmZlcigpKSk7YnJlYWt9fWNhdGNoe319fX0KIGRvbmVbc2NyZWVuXT17ZmlsZTpmLC4uLmxhc3R9O2NvbnNvbGUubG9nKCgoRGF0ZS5ub3coKS10MCkvMTAwMCkudG9GaXhlZCgwKSxzY3JlZW4sbGFzdD8uY29uZGl0aW9uLChsYXN0Py5yZWFzb258fCcnKS5zbGljZSgwLDE2MCkpO2ZzLndyaXRlRmlsZVN5bmMob3V0Kycvc2NyZWVucy5qc29uJyxKU09OLnN0cmluZ2lmeShkb25lLG51bGwsMSkpfQpwcm9jZXNzLmV4aXQoKX0pKCkuY2F0Y2goZT0+e2NvbnNvbGUubG9nKFN0cmluZyhlKSk7cHJvY2Vzcy5leGl0KDEpfSk7Cg== | base64 -d > $W/ask.cjs; echo PHNjcmlwdD5pZihsb2NhdGlvbi5wYXRobmFtZSE9PSIvZXhwbG9yZSIpaGlzdG9yeS5yZXBsYWNlU3RhdGUobnVsbCwiIiwiL2V4cGxvcmUiKTt7Y29uc3QgUj17IkF1dGhTZXJ2aWNlL1JlZnJlc2hUb2tlbiI6ICJDZ3RoWVdFdVltSmlMbU5qWXhJR0NJQ3UxN3NHIiwgIkF1dGhTZXJ2aWNlL0dldEN1cnJlbnRVc2VyIjogIkNpd0tDblZ6WlhKekwyMXBibUVTQkcxcGJtRWFCRTFwYm1GQUFrZ0JVZ1lJZ0wzM3R3WmFCZ2lBdmZlM0JnPT0iLCAiSW5zdGFuY2VTZXJ2aWNlL0dldEluc3RhbmNlUHJvZmlsZSI6ICJDZ1l3TGpNd0xqQWlBRG9zQ2dwMWMyVnljeTl0YVc1aEVnUnRhVzVoR2dSTmFXNWhRQUpJQVZJR0NJQzk5N2NHV2dZSWdMMzN0d1k9IiwgIkluc3RhbmNlU2VydmljZS9CYXRjaEdldEluc3RhbmNlU2V0dGluZ3MiOiAiQ2gwS0dXbHVjM1JoYm1ObEwzTmxkSFJwYm1kekwwZEZUa1ZTUVV3U0FBPT0iLCAiSW5zdGFuY2VTZXJ2aWNlL0dldEluc3RhbmNlU2V0dGluZyI6ICJDaGxwYm5OMFlXNWpaUzl6WlhSMGFXNW5jeTlIUlU1RlVrRk1FZ0E9IiwgIk1lbW9TZXJ2aWNlL0xpc3RNZW1vcyI6ICJDbkFLQ0cxbGJXOXpMMjB4RWdwMWMyVnljeTl0YVc1aEloOVhZWFJsY2lCMGFHVWdjR3hoYm5SeklHOXVJSFJvWlNCaVlXeGpiMjU1TUFNNEFYSUFlaDlYWVhSbGNpQjBhR1VnY0d4aGJuUnpJRzl1SUhSb1pTQmlZV3hqYjI1NWdnRUdDT0RTMGJzR2lnRUdDT0RTMGJzR0NtZ0tDRzFsYlc5ekwyMHlFZ3AxYzJWeWN5OXRhVzVoSWh0Q2IyOXJJSFJvWlNCMGNtRnBiaUIwYnlBcUtrSjFjMkZ1S2lvd0F6Z0JjZ0I2RzBKdmIyc2dkR2hsSUhSeVlXbHVJSFJ2SUNvcVFuVnpZVzRxS29JQkJnaUFvc0s3Qm9vQkJnaUFvc0s3Qmc9PSIsICJVc2VyU2VydmljZS9CYXRjaEdldFVzZXJzIjogIkNpd0tDblZ6WlhKekwyMXBibUVTQkcxcGJtRWFCRTFwYm1GQUFrZ0JVZ1lJZ0wzM3R3WmFCZ2lBdmZlM0JnPT0iLCAiVXNlclNlcnZpY2UvR2V0VXNlciI6ICJDZ3AxYzJWeWN5OXRhVzVoRWdSdGFXNWhHZ1JOYVc1aFFBSklBVklHQ0lDOTk3Y0dXZ1lJZ0wzM3R3WT0ifTt3aW5kb3cuX19hc2tlZD1bXTt3aW5kb3cuZmV0Y2g9YXN5bmMoaSxvKT0+e2NvbnN0IHU9U3RyaW5nKGkmJmkudXJsfHxpKSxrPXUuc3BsaXQoIm1lbW9zLmFwaS4iKVsxXXx8dTtfX2Fza2VkLnB1c2goayk7CmlmKGsgaW4gUilyZXR1cm4gbmV3IFJlc3BvbnNlKFVpbnQ4QXJyYXkuZnJvbShhdG9iKFJba10pLGM9PmMuY2hhckNvZGVBdCgwKSkse3N0YXR1czoyMDAsaGVhZGVyczp7ImNvbnRlbnQtdHlwZSI6ImFwcGxpY2F0aW9uL3Byb3RvIn19KTsKcmV0dXJuIG5ldyBSZXNwb25zZShuZXcgVWludDhBcnJheSgwKSx7c3RhdHVzOjIwMCxoZWFkZXJzOnsiY29udGVudC10eXBlIjoiYXBwbGljYXRpb24vcHJvdG8ifX0pfTsKZG9jdW1lbnQuYWRkRXZlbnRMaXN0ZW5lcigiRE9NQ29udGVudExvYWRlZCIsKCk9PnNldFRpbWVvdXQoKCk9PmRvY3VtZW50LmRvY3VtZW50RWxlbWVudC5zZXRBdHRyaWJ1dGUoImRhdGEtYXNrZWQiLF9fYXNrZWQuam9pbigiICIpKSwzMDAwKSl9PC9zY3JpcHQ+ | base64 -d > $W/script.html
# 1. The tests that a draft does not run.
cargo test --locked -p dui --bins dev_elements > $OUT/logs/dev.txt 2>&1 || code=1; grep -E "^test |FAILED|panicked|^error" $OUT/logs/dev.txt | head -30
cargo test --locked -p dui-core -p dui-layout shadow > $OUT/logs/core.txt 2>&1 || code=1; grep -E "^test result: .* [1-9][0-9]* passed|FAILED|panicked|^error" $OUT/logs/core.txt | head
cargo test --locked -p dui --test browserless_expand_cli > $OUT/logs/expand.txt 2>&1 || code=1; grep -E "^test result|FAILED|panicked|^error" $OUT/logs/expand.txt | head -20
cargo clippy --locked --workspace -- -D warnings -D clippy::unwrap_used > $OUT/logs/clippy.txt 2>&1 && cargo clippy --locked --workspace --all-targets -- -D warnings >> $OUT/logs/clippy.txt 2>&1 && echo "clippy workspace clean" || { code=1; grep -A6 "^error" $OUT/logs/clippy.txt | head -40; }
cargo clippy --locked --manifest-path adapters/render-gpui/Cargo.toml --all-targets -- -D warnings > $OUT/logs/clippy-gpui.txt 2>&1 && echo "clippy render-gpui clean" || { code=1; grep -A6 "^error" $OUT/logs/clippy-gpui.txt | head -40; }
rm -rf target/debug adapters/render-gpui/target/debug; echo "checks $code $(date +%T)"
# 2. The programs: this head, this head on the Rust document, and main.
build(){ DUI_RUST_DOM=$2 cargo build --release --locked -p dui --bin dui > $OUT/logs/build-$1.log 2>&1 || { tail -n 30 $OUT/logs/build-$1.log; exit 1; }; cp target/release/dui $W/dui-$1; }
build new 0; build rust 1
cargo build --release --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target --bin draw-models > $OUT/logs/draw.log 2>&1 || { tail -n 30 $OUT/logs/draw.log; exit 1; }
cp adapters/render-gpui/target/release/draw-models $W/draw-models
git fetch -q --depth=1 origin 7426a56d84ffff00756345638622cf263a133224; git checkout -q -f 7426a56d84ffff00756345638622cf263a133224 || exit 1; build main 0; git checkout -q -f $head; echo "built $(date +%T)"
# 3. The apps.
( git init -q $W/memos && cd $W/memos && git fetch -q --depth=1 https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61 && git checkout -q -f FETCH_HEAD && cd web && npx -y pnpm@11.28.11 install --frozen-lockfile --ignore-scripts && python3 -I -c "import sys;s=open('index.html').read();open('index.html','w').write(s.replace('<head>','<head>'+open(sys.argv[1]).read(),1))" $W/script.html ) > $OUT/logs/memos.log 2>&1 || { tail -n 20 $OUT/logs/memos.log; code=1; }
date=$(node -p "require('$W/memos/web/package.json').dependencies['@github/relative-time-element']"); echo "the date element of memos: $date"
mkdir -p $W/astro/src/pages $W/next/app/broken $W/next/app/card
cat > $W/astro/package.json <<J
{"name":"both","type":"module","private":true,"dependencies":{"astro":"latest","@github/relative-time-element":"$date"}}
J
echo 'export default {};' > $W/astro/astro.config.mjs
page(){ printf '<html lang="en"><head><title>%s</title></head><body><h1>%s</h1><p>Saved <relative-time datetime="2024-03-01T00:00:00Z">March 1</relative-time></p>%s<script>import "@github/relative-time-element";%s</script></body></html>\n' "$1" "$1" "$2" "$3"; }
page Date '' '' > $W/astro/src/pages/index.astro
page Card '<x-card>light</x-card>' 'customElements.define("x-card",class extends HTMLElement{connectedCallback(){this.attachShadow({mode:"open"}).innerHTML="<style>p{color:red}</style><p>in the card</p><slot></slot>"}});' > $W/astro/src/pages/card.astro
cat > $W/next/package.json <<J
{"name":"both-next","private":true,"dependencies":{"next":"16.4.6","react":"^19","react-dom":"^19","@github/relative-time-element":"$date"}}
J
echo 'export default function L({children}){return <html lang="en"><body>{children}</body></html>}' > $W/next/app/layout.jsx
cat > $W/next/app/when.jsx <<'J'
'use client';
import { createElement, useEffect } from 'react';
export default function When({ error, card }) {
  useEffect(() => {
    import('@github/relative-time-element');
    if (card && !customElements.get('x-card')) customElements.define('x-card', class extends HTMLElement { connectedCallback() { this.attachShadow({ mode: 'open' }).innerHTML = '<style>p{color:red}</style><p>in the card</p><slot></slot>'; } });
    if (error) throw new Error('the effect fails');
  }, []);
  return <main><h1>Next</h1><p>Saved {createElement('relative-time', { datetime: '2024-03-01T00:00:00Z', suppressHydrationWarning: true }, 'March 1')}</p>{card && createElement('x-card', null, 'light')}</main>;
}
J
echo "import When from './when';export default function P(){return <When/>}" > $W/next/app/page.jsx
echo "import When from '../when';export default function P(){return <When error/>}" > $W/next/app/broken/page.jsx
echo "import When from '../when';export default function P(){return <When card/>}" > $W/next/app/card/page.jsx
for a in astro next; do ( cd $W/$a && npm install --ignore-scripts && if [ $a = next ]; then npx next build; else npx astro build; fi ) > $OUT/logs/$a.log 2>&1 || { tail -n 20 $OUT/logs/$a.log; code=1; }; done
echo "apps ready $(date +%T)"
# 4. Each app with its development server. Every program is stopped by its saved number.
P=6100
for a in astro next memos; do D=$W/$a; [ $a = memos ] && D=$W/memos/web
 for v in main new rust; do P=$((P+2)); V=$((P+1)); H=$W/home-$a-$v; L=$OUT/logs/$a-$v; O=$W/out/$a-$v; mkdir -p $H; cd $D
  case $a in astro) C="node_modules/.bin/astro dev --port $P --host localhost"; S="route:/ route:/card";; next) C="node_modules/.bin/next dev -p $P -H localhost"; S="route:/ route:/card route:/broken";; memos) C="node_modules/.bin/vite --port $P --strictPort --host localhost"; S=route:/explore;; esac
  HOME=$H timeout 600 $W/dui-$v map . > $L-map.json 2> $L-map.err; run=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $L-map.json)
  HOME=$H env -u CI $C > $L-dev.log 2>&1 < /dev/null & A=$!
  curl -s -o /dev/null --retry 120 --retry-connrefused --retry-delay 1 -m 180 http://localhost:$P/
  HOME=$H DUI_GPUI_WEB_DIR=$W/web $W/dui-$v serve "$run" --port $V --server http://localhost:$P > $L-serve.log 2>&1 < /dev/null & B=$!
  curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://127.0.0.1:$V/
  for s in 1440x920 390x844; do mkdir -p $O/$s; EACH=90000 timeout 400 node $W/ask.cjs $V ${s%x*} ${s#*x} $O/$s $S > $L-$s.log 2>&1 < /dev/null; sed 1d $L-$s.log | sed -E "s/^[0-9]+ /RESULT $a $v $s /"
   for m in $O/$s/*.model.json; do [ -f "$m" ] || continue; n=$a-$(basename $m .model.json)-$s-$v; printf "$m\t$OUT/$n.png\t${s%x*}\t${s#*x}\n"
    python3 -I - "$m" "$n" >> $OUT/words.txt <<'Y'
import json,re,sys
t=open(sys.argv[1]).read(); m=json.loads(t)
print(sys.argv[2],'elements',{k:t.count('"tag":"%s"'%k)+t.count('"tag": "%s"'%k) for k in('relative-time','x-card','astro-dev-toolbar','nextjs-portal')},'notes',sorted({d['code'] for d in m.get('diagnostics',[])}))
Y
   done > $O/draw-$s.txt; timeout 300 $W/draw-models $O/draw-$s.txt > $L-draw-$s.log 2>&1 || echo "$a $v $s not drawn"; done
  kill $B $A; wait $B $A 2>/dev/null; done; done
cat $OUT/words.txt; echo "end $(date +%T)"; exit $code
