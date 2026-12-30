# Pictures of three pages with components in shadow trees: the browser viewer, dui desktop and Chrome.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_TERM_COLOR=never; R=$PWD; W=$HOME/work; mkdir -p "$W/pages/card"; cd "$W"
sudo apt-get install -y -q --no-install-recommends mesa-vulkan-drivers fonts-noto-color-emoji >/dev/null 2>&1
mkdir trunk; curl -fsSL --retry 3 https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz -o trunk.tgz
echo '26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  trunk.tgz' | sha256sum -c -; tar -xzf trunk.tgz -C trunk trunk; export PATH=$W/trunk:$PATH
( git clone -q --filter=blob:none https://github.com/usememos/memos.git memos; cd memos; git checkout -q 953676f08144512d293696ce1828a09d568a6a61; cd web
  npx -y pnpm@11.0.1 install --frozen-lockfile >"$W/pnpm.txt" 2>&1 && npx -y pnpm@11.0.1 build >>"$W/pnpm.txt" 2>&1; cp -r dist "$W/pages/memos" ) & memos=$!
( mkdir sl; cd sl; npm pack -s @shoelace-style/shoelace@2.20.1 >/dev/null; tar -xzf *.tgz; mkdir -p "$W/pages/card"; cp -r package/cdn "$W/pages/card/shoelace" ) & card=$!
cd "$W"; cp "$R/adapters/render-gpui/scripts/chromium.mts" .
echo aW1wb3J0IGZzIGZyb20gIm5vZGU6ZnMiOwppbXBvcnQgeyBsYXVuY2hDaHJvbWUgfSBmcm9tICIuL2Nocm9taXVtLm10cyI7CmNvbnN0IFt1cmwsIG91dCwgY2xpY2ssIHNpemUgPSAiMTQ0MHg5MjAiXSA9IHByb2Nlc3MuYXJndi5zbGljZSgyKTsKY29uc3QgeyBjaHJvbWUsIGNhbGwgfSA9IGF3YWl0IGxhdW5jaENocm9tZSguLi4oc2l6ZS5zcGxpdCgieCIpLm1hcChOdW1iZXIpIGFzIFtudW1iZXIsIG51bWJlcl0pKTsKY29uc3Qgc2hvdCA9IGFzeW5jIChuYW1lOiBzdHJpbmcpID0+IGZzLndyaXRlRmlsZVN5bmMobmFtZSwgQnVmZmVyLmZyb20oKChhd2FpdCBjYWxsKCJQYWdlLmNhcHR1cmVTY3JlZW5zaG90IiwgeyBmb3JtYXQ6ICJwbmciIH0pKSBhcyB7IGRhdGE6IHN0cmluZyB9KS5kYXRhLCAiYmFzZTY0IikpOwpjb25zdCByZXN0ID0gKG1zOiBudW1iZXIpID0+IG5ldyBQcm9taXNlKChkb25lKSA9PiBzZXRUaW1lb3V0KGRvbmUsIG1zKSk7CmF3YWl0IGNhbGwoIlBhZ2UubmF2aWdhdGUiLCB7IHVybCB9KTsgYXdhaXQgcmVzdCgxMjAwMCk7IAppZiAoY2xpY2spIHsgZm9yIChjb25zdCBhdCBvZiBjbGljay5zcGxpdCgiOyIpKSB7IGNvbnN0IFt4LCB5XSA9IGF0LnNwbGl0KCIsIikubWFwKE51bWJlcik7CiAgZm9yIChjb25zdCB0eXBlIG9mIFsibW91c2VNb3ZlZCIsICJtb3VzZVByZXNzZWQiLCAibW91c2VSZWxlYXNlZCJdKSBhd2FpdCBjYWxsKCJJbnB1dC5kaXNwYXRjaE1vdXNlRXZlbnQiLCB7IHR5cGUsIHgsIHksIGJ1dHRvbjogdHlwZSA9PT0gIm1vdXNlTW92ZWQiID8gIm5vbmUiIDogImxlZnQiLCBjbGlja0NvdW50OiAxIH0pOwogIGF3YWl0IHJlc3QoMTUwMCk7IGF3YWl0IHNob3Qob3V0LnJlcGxhY2UoIi5wbmciLCAiLW1lbnUucG5nIikpOyB9IGF3YWl0IHJlc3QoMTQwMDApOyB9CmlmIChwcm9jZXNzLmVudi5LRVlTKSBmb3IgKGxldCBpID0gMTsgaSA8PSAxMjsgaSsrKSB7CiAgZm9yIChjb25zdCB0eXBlIG9mIFsia2V5RG93biIsICJrZXlVcCJdKSBhd2FpdCBjYWxsKCJJbnB1dC5kaXNwYXRjaEtleUV2ZW50IiwgeyB0eXBlLCBrZXk6ICItIiwgY29kZTogIk1pbnVzIiwgd2luZG93c1ZpcnR1YWxLZXlDb2RlOiAxODksIC4uLih0eXBlID09PSAia2V5RG93biIgPyB7IHRleHQ6ICItIiB9IDoge30pIH0pOwogIGF3YWl0IHJlc3QoNzAwKTsgaWYgKGkgJSAyID09PSAwKSBhd2FpdCBzaG90KG91dC5yZXBsYWNlKCIucG5nIiwgYC0ke2l9LnBuZ2ApKTsgfQphd2FpdCBzaG90KG91dCk7IGNocm9tZS5raWxsKCk7IHByb2Nlc3MuZXhpdCgwKTsK | base64 -d >view.mts; echo aW1wb3J0IGZzIGZyb20gIm5vZGU6ZnMiOwppbXBvcnQgeyBsYXVuY2hDaHJvbWUgfSBmcm9tICIuL2Nocm9taXVtLm10cyI7CmNvbnN0IFtzaXplLCBvdXQsIHVybF0gPSBwcm9jZXNzLmFyZ3Yuc2xpY2UoMik7CmNvbnN0IFt3LCBoXSA9IHNpemUuc3BsaXQoIngiKS5tYXAoTnVtYmVyKTsKY29uc3QgeyBjaHJvbWUsIGNhbGwgfSA9IGF3YWl0IGxhdW5jaENocm9tZSh3LCBoKTsKLy8gVGhlIHNhbWUgZml4ZWQgY2xvY2sgYXMgdGhlIHdvcmtlci4KYXdhaXQgY2FsbCgiUGFnZS5hZGRTY3JpcHRUb0V2YWx1YXRlT25OZXdEb2N1bWVudCIsIHsgc291cmNlOiBge2NvbnN0IEQ9RGF0ZSxvPTE3MzU2ODk2MDAwMDAtRC5ub3coKTsKZ2xvYmFsVGhpcy5EYXRlPWNsYXNzIGV4dGVuZHMgRHtjb25zdHJ1Y3RvciguLi5hKXthLmxlbmd0aD9zdXBlciguLi5hKTpzdXBlcihELm5vdygpK28pfXN0YXRpYyBub3coKXtyZXR1cm4gRC5ub3coKStvfX19YCB9KTsKYXdhaXQgY2FsbCgiUGFnZS5uYXZpZ2F0ZSIsIHsgdXJsOiB1cmwgfSk7CmF3YWl0IG5ldyBQcm9taXNlKChkb25lKSA9PiBzZXRUaW1lb3V0KGRvbmUsIDcwMDApKTsKY29uc3Qgc2hvdCA9IChhd2FpdCBjYWxsKCJQYWdlLmNhcHR1cmVTY3JlZW5zaG90IiwgeyBmb3JtYXQ6ICJwbmciIH0pKSBhcyB7IGRhdGE6IHN0cmluZyB9Owpmcy53cml0ZUZpbGVTeW5jKG91dCwgQnVmZmVyLmZyb20oc2hvdC5kYXRhLCAiYmFzZTY0IikpOwpjb25zdCByID0gYXdhaXQgY2FsbCgiUnVudGltZS5ldmFsdWF0ZSIsIHsgcmV0dXJuQnlWYWx1ZTogdHJ1ZSwgZXhwcmVzc2lvbjogIkpTT04uc3RyaW5naWZ5KFsuLi5kb2N1bWVudC5xdWVyeVNlbGVjdG9yQWxsKCdyZWxhdGl2ZS10aW1lJyldLm1hcChlPT5bZS5zaGFkb3dSb290LnRleHRDb250ZW50LGUuZ2V0Qm91bmRpbmdDbGllbnRSZWN0KCkudG9KU09OKCldKSkiIH0pOwpjb25zb2xlLmxvZyhzaXplLCBKU09OLnN0cmluZ2lmeSgociBhcyBhbnkpLnJlc3VsdC52YWx1ZSkpOwpjaHJvbWUua2lsbCgpOyBwcm9jZXNzLmV4aXQoMCk7Cg== | base64 -d >chrome.mts; echo PHNjcmlwdD5pZihsb2NhdGlvbi5wYXRobmFtZSE9PSIvZXhwbG9yZSIpaGlzdG9yeS5yZXBsYWNlU3RhdGUobnVsbCwiIiwiL2V4cGxvcmUiKTt7Y29uc3QgUj17IkF1dGhTZXJ2aWNlL1JlZnJlc2hUb2tlbiI6ICJDZ3RoWVdFdVltSmlMbU5qWXhJR0NJQ3UxN3NHIiwgIkF1dGhTZXJ2aWNlL0dldEN1cnJlbnRVc2VyIjogIkNpd0tDblZ6WlhKekwyMXBibUVTQkcxcGJtRWFCRTFwYm1GQUFrZ0JVZ1lJZ0wzM3R3WmFCZ2lBdmZlM0JnPT0iLCAiSW5zdGFuY2VTZXJ2aWNlL0dldEluc3RhbmNlUHJvZmlsZSI6ICJDZ1l3TGpNd0xqQWlBRG9zQ2dwMWMyVnljeTl0YVc1aEVnUnRhVzVoR2dSTmFXNWhRQUpJQVZJR0NJQzk5N2NHV2dZSWdMMzN0d1k9IiwgIkluc3RhbmNlU2VydmljZS9CYXRjaEdldEluc3RhbmNlU2V0dGluZ3MiOiAiQ2gwS0dXbHVjM1JoYm1ObEwzTmxkSFJwYm1kekwwZEZUa1ZTUVV3U0FBPT0iLCAiSW5zdGFuY2VTZXJ2aWNlL0dldEluc3RhbmNlU2V0dGluZyI6ICJDaGxwYm5OMFlXNWpaUzl6WlhSMGFXNW5jeTlIUlU1RlVrRk1FZ0E9IiwgIk1lbW9TZXJ2aWNlL0xpc3RNZW1vcyI6ICJDbkFLQ0cxbGJXOXpMMjB4RWdwMWMyVnljeTl0YVc1aEloOVhZWFJsY2lCMGFHVWdjR3hoYm5SeklHOXVJSFJvWlNCaVlXeGpiMjU1TUFNNEFYSUFlaDlYWVhSbGNpQjBhR1VnY0d4aGJuUnpJRzl1SUhSb1pTQmlZV3hqYjI1NWdnRUdDT0RTMGJzR2lnRUdDT0RTMGJzR0NtZ0tDRzFsYlc5ekwyMHlFZ3AxYzJWeWN5OXRhVzVoSWh0Q2IyOXJJSFJvWlNCMGNtRnBiaUIwYnlBcUtrSjFjMkZ1S2lvd0F6Z0JjZ0I2RzBKdmIyc2dkR2hsSUhSeVlXbHVJSFJ2SUNvcVFuVnpZVzRxS29JQkJnaUFvc0s3Qm9vQkJnaUFvc0s3Qmc9PSIsICJVc2VyU2VydmljZS9CYXRjaEdldFVzZXJzIjogIkNpd0tDblZ6WlhKekwyMXBibUVTQkcxcGJtRWFCRTFwYm1GQUFrZ0JVZ1lJZ0wzM3R3WmFCZ2lBdmZlM0JnPT0iLCAiVXNlclNlcnZpY2UvR2V0VXNlciI6ICJDZ3AxYzJWeWN5OXRhVzVoRWdSdGFXNWhHZ1JOYVc1aFFBSklBVklHQ0lDOTk3Y0dXZ1lJZ0wzM3R3WT0ifTt3aW5kb3cuX19hc2tlZD1bXTt3aW5kb3cuZmV0Y2g9YXN5bmMoaSxvKT0+e2NvbnN0IHU9U3RyaW5nKGkmJmkudXJsfHxpKSxrPXUuc3BsaXQoIm1lbW9zLmFwaS4iKVsxXXx8dTtfX2Fza2VkLnB1c2goayk7CmlmKGsgaW4gUilyZXR1cm4gbmV3IFJlc3BvbnNlKFVpbnQ4QXJyYXkuZnJvbShhdG9iKFJba10pLGM9PmMuY2hhckNvZGVBdCgwKSkse3N0YXR1czoyMDAsaGVhZGVyczp7ImNvbnRlbnQtdHlwZSI6ImFwcGxpY2F0aW9uL3Byb3RvIn19KTsKcmV0dXJuIG5ldyBSZXNwb25zZShuZXcgVWludDhBcnJheSgwKSx7c3RhdHVzOjIwMCxoZWFkZXJzOnsiY29udGVudC10eXBlIjoiYXBwbGljYXRpb24vcHJvdG8ifX0pfTsKZG9jdW1lbnQuYWRkRXZlbnRMaXN0ZW5lcigiRE9NQ29udGVudExvYWRlZCIsKCk9PnNldFRpbWVvdXQoKCk9PmRvY3VtZW50LmRvY3VtZW50RWxlbWVudC5zZXRBdHRyaWJ1dGUoImRhdGEtYXNrZWQiLF9fYXNrZWQuam9pbigiICIpKSwzMDAwKSl9PC9zY3JpcHQ+ | base64 -d >script.html; echo PCFkb2N0eXBlIGh0bWw+CjxodG1sIGxhbmc9ImVuIj48aGVhZD48bWV0YSBjaGFyc2V0PSJ1dGYtOCI+PHRpdGxlPlNob3A8L3RpdGxlPgo8bGluayByZWw9InN0eWxlc2hlZXQiIGhyZWY9Ii4vc2hvZWxhY2UvdGhlbWVzL2xpZ2h0LmNzcyI+CjxzdHlsZT5ib2R5e21hcmdpbjoyNHB4O2ZvbnQtZmFtaWx5OnNhbnMtc2VyaWZ9c2wtY2FyZHt3aWR0aDozMjBweH08L3N0eWxlPjwvaGVhZD4KPGJvZHk+PGgxPk9yZGVyIDEwMjQ8L2gxPjxzbC1jYXJkIGlkPSJvcmRlciI+WW91ciBvcmRlciBpcyByZWFkeS48L3NsLWNhcmQ+CjxzY3JpcHQgdHlwZT0ibW9kdWxlIj4KaW1wb3J0ICIuL3Nob2VsYWNlL2NvbXBvbmVudHMvY2FyZC9jYXJkLmpzIjsKY29uc3QgY2FyZCA9IGRvY3VtZW50LnF1ZXJ5U2VsZWN0b3IoIiNvcmRlciIpOwphd2FpdCBjYXJkLnVwZGF0ZUNvbXBsZXRlOwovLyBUaGUgdG90YWwgY29tZXMgbGF0ZXIsIGFzIGZyb20gYSBzZXJ2ZXIuCnNldFRpbWVvdXQoKCkgPT4gewogIGNvbnN0IHRvdGFsID0gZG9jdW1lbnQuY3JlYXRlRWxlbWVudCgiZGl2Iik7CiAgdG90YWwuc2xvdCA9ICJmb290ZXIiOwogIHRvdGFsLnRleHRDb250ZW50ID0gIlRvdGFsOiA0MiBFVVIiOwogIGNhcmQuYXBwZW5kKHRvdGFsKTsKfSwgNTApOwovLyBUaGUgc2FtZSBjYXJkIHdpdGhvdXQgdGhlIGNvbW1lbnRzIHRoYXQgTGl0IHdyaXRlcy4Kc2V0VGltZW91dCgoKSA9PiB7CiAgY29uc3Qgd2FsayA9IGRvY3VtZW50LmNyZWF0ZVRyZWVXYWxrZXIoY2FyZC5zaGFkb3dSb290LCBOb2RlRmlsdGVyLlNIT1dfQ09NTUVOVCksIGZvdW5kID0gW107CiAgd2hpbGUgKHdhbGsubmV4dE5vZGUoKSkgZm91bmQucHVzaCh3YWxrLmN1cnJlbnROb2RlKTsKICBmb3IgKGNvbnN0IGNvbW1lbnQgb2YgZm91bmQpIGNvbW1lbnQucmVtb3ZlKCk7Cn0sIDEwMCk7Cjwvc2NyaXB0PjwvYm9keT48L2h0bWw+Cg== | base64 -d >pages/card/index.html
cat >dates.py <<'P'
# What the server has for the page and what the layout draws of it, as text.
import json,sys,glob,subprocess,time,urllib.request,urllib.parse
def plain(m):
    if 'sharedStyles' not in m: return m
    D,L=m['sharedStyles']['declarations'],m['sharedStyles']['lists']
    def walk(v):
        if isinstance(v,list): return [walk(x) for x in v]
        if not isinstance(v,dict): return v
        v={k:walk(x) for k,x in v.items()}
        if 'styleList' in v: v['style']=[D[i] for i in L[v.pop('styleList')]]
        return v
    return walk(m['model'])
who,dui,port,home=sys.argv[1:5]
raw=lambda p:urllib.request.urlopen(f'http://127.0.0.1:{port}{p}',timeout=60).read()
key=json.loads(raw('/archive/runs.json'))
key=(key if isinstance(key,list) else key.get('runs'))[0]['key']
src=json.load(open(glob.glob(home+'/**/source-model.json',recursive=True,include_hidden=True)[0])); screen=src['screens'][0]['id']
for w,h in ((390,844),(1440,920)):
    since='';row={};end=time.time()+120
    while time.time()<end:
        a=json.loads(raw('/api/live?'+urllib.parse.urlencode({'run':key,'screen':screen,'width':w,'height':h})+since)); since='&since=%d'%a['revision']
        row=next((x for x in a['screens'] if x['screen']==screen),row)
        if row and row['condition']!='loading': break
    print(who,w,h,row.get('condition'),row.get('reason'),flush=True)
    if not row.get('picture'): continue
    text=raw('/api/live/model?number=%d'%row['picture']['number']).decode(); open('m.json','w').write(text); m=plain(json.loads(text)); json.dump(m,open('m.json','w'))
    print('  dates in the model:',[t for t in ('2 hours ago','Sun, Dec 29, 2024') if t in text])
    r=subprocess.run([dui,'layout-boxes','m.json','--component',m['components'][0]['id'],'--width',str(w),'--height',str(h),'--tree-out','m.tree','--out','m.boxes'],capture_output=True,text=True)
    if r.returncode: print('  layout failed',r.stderr[-300:]); continue
    boxes=json.load(open('m.boxes')); lines=[t['text'] for b in boxes for t in b['textLines']]
    print('  dates drawn:',[t for t in lines if 'ago' in t or '2024' in t],'of',len(lines),'lines; hosts',[(b['tag'],b['width'],b['height']) for b in boxes if b['tag'] in('relative-time','sl-card')],flush=True)
P
echo "== 1. main: does it draw the dates of memos?"
wait $memos || { tail -30 "$W/pnpm.txt"; exit 1; }; wait $card
python3 - <<'P'
p='pages/memos/index.html'; s=open(p).read(); open(p,'w').write(s.replace('<head>','<head>'+open('script.html').read(),1))
P
M=$W/main; git -C "$R" worktree add -q --detach "$M" 25d12a21e9da425853418a2bae209e7620eccf99; ln -s "$R/node_modules" "$M/node_modules"
( cd "$M"; cargo build --locked -p dui 2>&1 | tail -2; DUI_GPUI_WEB_DIR=$M/adapters/render-gpui/target/web cargo run --locked -q -p dui-check -- gpui-web-build --viewer 2>&1 | tail -2 )
D=$M/target/debug/dui; $D --version; export DUI_CHROMIUM=$(command -v google-chrome); H=$W/home-main; mkdir -p "$H"
( cd pages/memos; HOME=$H timeout 120 $D map . --html-dir . --direct-only >"$OUT/map-main.txt" 2>&1 )
HOME=$H DUI_GPUI_WEB_DIR=$M/adapters/render-gpui/target/web timeout 900 $D open "$(dirname "$(find "$H" -name source-model.json | head -1)")" --port 47340 --no-open >"$OUT/open-main.txt" 2>&1 & mainview=$!
sleep 5; python3 dates.py main $D 47340 "$H" || echo "the text answer failed, see the pictures"
node view.mts http://127.0.0.1:47340/ "$OUT/main-memos-390.png"; node view.mts http://127.0.0.1:47340/ "$OUT/main-memos-1440.png" 1327,28; node view.mts http://127.0.0.1:47340/ "$OUT/main-memos-phone.png" "" 390x844
kill $mainview || true; rm -rf "$M/target" "$M/adapters/render-gpui/target"
echo "== 2. the head: pictures"
cd "$R"; export DUI_GPUI_WEB_DIR=$R/adapters/render-gpui/target/web
( cargo build --locked --manifest-path apps/desktop/Cargo.toml >"$W/desktop.txt" 2>&1 || { tail -40 "$W/desktop.txt"; exit 1; } ) & desk=$!
cargo build --locked -p dui 2>&1 | tail -3
cargo run --locked -q -p dui-check -- gpui-web-build --viewer 2>&1 | tail -3
wait $desk
D=$R/target/debug/dui; DD=$(ls "$R"/apps/desktop/target/debug/dui-desktop); export DUI_DESKTOP_BIN=$DD DUI_CHROMIUM=$(command -v google-chrome); $D --version
cd "$W"
p=47350
for n in card memos; do p=$((p+1)); H=$W/home-$n; mkdir -p "$H"
  ( cd pages/$n; HOME=$H timeout 120 $D map . --html-dir . --direct-only >"$OUT/map-$n.txt" 2>&1 ) || true
  run=$(dirname "$(find "$H" -name source-model.json | head -1)")
  HOME=$H timeout 900 $D open "$run" --port $p --no-open >"$OUT/open-$n.txt" 2>&1 &
  ( cd pages/$n; python3 - $((p+100)) <<'P'
import http.server,sys,os
class H(http.server.SimpleHTTPRequestHandler):
    def do_GET(self):
        if not os.path.isfile('.'+self.path.split('?')[0]): self.path='/index.html'
        super().do_GET()
    def log_message(self,*a): pass
http.server.ThreadingHTTPServer(('127.0.0.1',int(sys.argv[1])),H).serve_forever()
P
  ) & sleep 5
  python3 dates.py head-$n $D $p "$H" || echo "the text answer failed, see the pictures"
  node view.mts http://127.0.0.1:$p/ "$OUT/web-$n-390.png"; node view.mts http://127.0.0.1:$p/ "$OUT/web-$n-1440.png" 1327,28
  node view.mts http://127.0.0.1:$p/ "$OUT/web-$n-phone.png" "" 390x844
  [ $n = memos ] || for k in 1440x920 390x844; do KEYS=1 node view.mts http://127.0.0.1:$p/ "$OUT/narrow-$k.png" "" $k; done
  curl -s "http://127.0.0.1:$p/api/runs" | head -c 1500 >"$OUT/runs-$n.txt" || true
  for s in 390x844 1440x920; do node chrome.mts $s "$OUT/chrome-$n-$s.png" http://127.0.0.1:$((p+100))/ || true
    HOME=$H timeout 200 $D desktop --run "$(basename "$run")" --view detail --width ${s%x*} --height ${s#*x} --snapshot-out "$OUT/desk-$n-$s.png" >"$OUT/desk-$n-$s.txt" 2>&1 || { echo "desktop $n $s failed"; tail -c 600 "$OUT/desk-$n-$s.txt"; }
    grep -o '"condition":"[a-z]*"\|"label":"[^"]*missing[^"]*"\|"reason":"[^"]*missing[^"]*"' "$OUT/desk-$n-$s.txt" | sort | uniq -c || true; done
done
kill $(jobs -p) 2>/dev/null || true
echo "== 2b. the same through the followed server: a small page with relative-time, memos without and with two memos"
cd "$W"; echo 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 | base64 -d | tar xz; ( cd small; npm install --no-audit --no-fund >/dev/null 2>&1 ); export F=$W D; bash follow.sh || echo "the followed part failed"; cd "$W"
echo "== 3. what /api/live says of every screen of three apps"
export NEXT_TELEMETRY_DISABLED=1 NG_CLI_ANALYTICS=false COREPACK_ENABLE_STRICT=0 npm_config_verify_deps_before_run=false; set +e
W=$HOME/ten; mkdir -p "$W"
P(){ npx -y pnpm@$1 install --frozen-lockfile; }
app(){ # name url commit folder install build
 ( set -e; git init -q "$W/$1"; cd "$W/$1"; git fetch -q --depth=1 $2 $3; git checkout -q FETCH_HEAD; cd $4; eval "$5"; export PATH=$PWD/node_modules/.bin:$PATH; eval "$6" ) >"$OUT/build-$1.txt" 2>&1; echo "$1 build $?"; }
set +e
app memos https://github.com/usememos/memos.git 953676f08144512d293696ce1828a09d568a6a61 web "P 11.0.1" "vite build"
app frigate https://github.com/blakeblackshear/frigate.git 9e4d0a6ba192bceeb86e49c33c7bd16833b1eb0b web "npm ci" "vite build --base=/"
app angular-realworld https://github.com/realworld-apps/angular-realworld-example-app.git a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c . "git submodule update --init --depth 1; npm ci" "ng build"
cat >"$W/ask.py" <<'Q'
import json,sys,time,glob,urllib.request,urllib.parse,collections,os
name,port,home=sys.argv[1:4]
get=lambda p:json.load(urllib.request.urlopen(f'http://127.0.0.1:{port}{p}',timeout=60))
runs=get('/archive/runs.json'); runs=runs if isinstance(runs,list) else runs.get('runs') or runs.get('entries'); run=runs[0]
key=run.get('key') or run.get('id')
file=glob.glob(home+'/**/source-model.json',recursive=True,include_hidden=True)[0]
screens=[s['id'] for s in json.load(open(file)).get('screens',[])]
out=[];start=time.time()
for w,h in ((390,844),(1440,920)):
    for s in screens:
        since='';row=None;end=time.time()+90
        while time.time()<end:
            q=urllib.parse.urlencode({'run':key,'screen':s,'width':w,'height':h})
            try: a=get('/api/live?'+q+since)
            except Exception as e: row={'condition':'error','reason':str(e)[:200]}; break
            since='&since=%d'%a['revision']
            new=[x for x in a['screens'] if x['screen']==s]
            if new: row=new[0]
            if row and row['condition']!='loading': break
        out.append((w,s,row['condition'],row.get('reason'),bool(row.get('picture'))))
c=collections.Counter((o[0],o[2],o[4]) for o in out)
print(name,len(screens),'screens',{f'{k[0]} {k[1]} picture={k[2]}':v for k,v in c.items()},'builtExecution',run.get('builtExecution'))
for o in out:
    if o[2]=='incomplete': print('  INCOMPLETE',name,*o[:2],o[3])
for r,n in collections.Counter(str(o[3])[:120] for o in out if o[2] not in('current','incomplete')).most_common(6): print('  ',n,r)
json.dump(out,open(os.environ['OUT']+f'/live-{name}.json','w'))
Q
mkdir -p "$W/stub"; echo x >"$W/stub/index.html"; echo x >"$W/stub/x.wasm"; D=$R/target/debug/dui; $D --version
one(){ n=$1 d=$2 p=$3; H=$W/home-$n; mkdir -p "$H"; cd "$W/$n/$d"; HOME=$H DUI_OFFLINE=1 timeout 900 $D map . >"$OUT/map-$n.json" 2>"$OUT/map-$n.txt" || tail -c 600 "$OUT/map-$n.txt"
 f=$(find "$H" -name source-model.json | head -1); [ -n "$f" ] || { echo "$n no map"; return; }
 HOME=$H DUI_GPUI_WEB_DIR=$W/stub timeout 5400 $D open "$(dirname "$f")" --port $p --no-open >"$OUT/open-$n.txt" 2>&1 & sleep 5; timeout 5000 python3 "$W/ask.py" $n $p "$H"; }
one memos web 47401 & t0=$!
one frigate web 47402 & t1=$!
one angular-realworld . 47403 & t2=$!
wait $t0
wait $t1
wait $t2
gzip -f "$OUT"/map-*.json; kill $(jobs -p) 2>/dev/null; exit 0

