sudo apt-get update >/dev/null; sudo apt-get install -y --no-install-recommends fonts-dejavu-core fonts-liberation libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers >/dev/null
export S="$OUT/scroll"; mkdir -p "$S"
cat > "$S/model.json" <<'MODEL'
{
  "schemaVersion": 1,
  "extractor": { "name": "dui-expand-test", "version": "0" },
  "files": [
    {
      "path": "src/routes/login.tsx",
      "language": "typescript",
      "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
      "imports": []
    }
  ],
  "components": [
    {
      "id": "src/routes/login.tsx#LoginCard",
      "name": "LoginCard",
      "location": { "file": "src/routes/login.tsx", "line": 20, "column": 1, "start": 500, "end": 900 },
      "slots": [
        {
          "id": "src/routes/login.tsx#LoginCard.consent",
          "name": "consent",
          "kind": "prop",
          "type": { "kind": "boolean" },
          "origin": "syntax",
          "location": { "file": "src/routes/login.tsx", "line": 21, "column": 3, "start": 520, "end": 527 }
        }
      ],
      "root": {
        "kind": "element",
        "id": "src/routes/login.tsx#LoginCard@0",
        "tag": "main",
        "children": [
          {
            "kind": "branch",
            "id": "src/routes/login.tsx#LoginCard@0.0",
            "on": { "kind": "slot", "slot": "src/routes/login.tsx#LoginCard.consent" },
            "arms": [
              {
                "when": { "truthy": true },
                "children": [
                  {
                    "kind": "element",
                    "id": "src/routes/login.tsx#LoginCard@0.0.0.0",
                    "tag": "section",
                    "children": [
                      {
                        "kind": "text",
                        "id": "src/routes/login.tsx#LoginCard@0.0.0.0.0",
                        "parts": [{ "kind": "literal", "value": "Terms consent" }],
                        "location": { "file": "src/routes/login.tsx", "line": 27, "column": 9, "start": 650, "end": 663 }
                      }
                    ],
                    "location": { "file": "src/routes/login.tsx", "line": 26, "column": 7, "start": 630, "end": 670 }
                  }
                ]
              },
              {
                "when": "otherwise",
                "children": [
                  {
                    "kind": "element",
                    "id": "src/routes/login.tsx#LoginCard@0.0.1.0",
                    "tag": "form",
                    "children": [
                      {
                        "kind": "element",
                        "id": "src/routes/login.tsx#LoginCard@0.0.1.0.0",
                        "tag": "label",
                        "children": [
                          {
                            "kind": "text",
                            "id": "src/routes/login.tsx#LoginCard@0.0.1.0.0.0",
                            "parts": [{ "kind": "literal", "value": "Email address" }],
                            "location": { "file": "src/routes/login.tsx", "line": 31, "column": 11, "start": 710, "end": 723 }
                          },
                          {
                            "kind": "element",
                            "id": "src/routes/login.tsx#LoginCard@0.0.1.0.0.1",
                            "tag": "input",
                            "location": { "file": "src/routes/login.tsx", "line": 31, "column": 24, "start": 724, "end": 746 }
                          }
                        ],
                        "location": { "file": "src/routes/login.tsx", "line": 31, "column": 9, "start": 700, "end": 760 }
                      },
                      {
                        "kind": "element",
                        "id": "src/routes/login.tsx#LoginCard@0.0.1.0.1",
                        "tag": "button",
                        "children": [
                          {
                            "kind": "text",
                            "id": "src/routes/login.tsx#LoginCard@0.0.1.0.1.0",
                            "parts": [{ "kind": "literal", "value": "Continue" }],
                            "location": { "file": "src/routes/login.tsx", "line": 32, "column": 28, "start": 790, "end": 798 }
                          }
                        ],
                        "location": { "file": "src/routes/login.tsx", "line": 32, "column": 9, "start": 770, "end": 810 }
                      }
                    ],
                    "location": { "file": "src/routes/login.tsx", "line": 30, "column": 7, "start": 690, "end": 820 }
                  }
                ]
              }
            ],
            "location": { "file": "src/routes/login.tsx", "line": 25, "column": 5, "start": 600, "end": 830 }
          }
        ],
        "location": { "file": "src/routes/login.tsx", "line": 24, "column": 3, "start": 590, "end": 840 }
      }
    },
    {
      "id": "src/routes/login.tsx#LoginPage",
      "name": "LoginPage",
      "location": { "file": "src/routes/login.tsx", "line": 40, "column": 1, "start": 1000, "end": 1200 },
      "slots": [
        {
          "id": "src/routes/login.tsx#LoginPage.session",
          "name": "session",
          "kind": "external",
          "type": { "kind": "unknown" },
          "source": "RootRoute.useRouteContext()",
          "origin": "syntax",
          "location": { "file": "src/routes/login.tsx", "line": 42, "column": 11, "start": 1030, "end": 1037 }
        },
        {
          "id": "src/routes/login.tsx#LoginPage.siteKey",
          "name": "siteKey",
          "kind": "external",
          "type": { "kind": "unknown" },
          "source": "Route.useLoaderData()",
          "origin": "syntax",
          "location": { "file": "src/routes/login.tsx", "line": 43, "column": 11, "start": 1060, "end": 1067 }
        },
        {
          "id": "src/routes/login.tsx#LoginPage.bag",
          "name": "bag",
          "kind": "external",
          "type": { "kind": "unknown" },
          "initial": {
            "kind": "record",
            "fields": {
              "busy": { "kind": "literal", "value": false },
              "step": { "kind": "literal", "value": "email" }
            }
          },
          "source": "useLoginFields({ router, session, siteKey })",
          "origin": "syntax",
          "location": { "file": "src/routes/login.tsx", "line": 44, "column": 9, "start": 1080, "end": 1125 }
        },
        {
          "id": "src/routes/login.tsx#LoginPage.enter",
          "name": "enter",
          "kind": "external",
          "type": { "kind": "unknown" },
          "source": "useLoginEntry(bag)",
          "origin": "syntax",
          "location": { "file": "src/routes/login.tsx", "line": 45, "column": 9, "start": 1130, "end": 1150 }
        },
        {
          "id": "src/routes/login.tsx#LoginPage.consent",
          "name": "consent",
          "kind": "external",
          "type": { "kind": "unknown" },
          "source": "useLoginAgree(bag, enter)",
          "origin": "syntax",
          "location": { "file": "src/routes/login.tsx", "line": 46, "column": 18, "start": 1160, "end": 1167 }
        }
      ],
      "root": {
        "kind": "element",
        "id": "src/routes/login.tsx#LoginPage@0",
        "tag": "div",
        "children": [
          {
            "kind": "instance",
            "id": "src/routes/login.tsx#LoginPage@0.0",
            "component": "src/routes/login.tsx#LoginCard",
            "props": {
              "consent": { "kind": "slot", "slot": "src/routes/login.tsx#LoginPage.consent" }
            },
            "location": { "file": "src/routes/login.tsx", "line": 51, "column": 7, "start": 1180, "end": 1195 }
          }
        ],
        "location": { "file": "src/routes/login.tsx", "line": 50, "column": 3, "start": 1170, "end": 1200 }
      }
    }
  ]
}
MODEL
cat > "$S/run.py" <<'PY'
import json,os,subprocess,http.server,threading,functools
S=os.environ['S']; T=os.environ['LABEL']; dui=os.path.abspath('target/debug/dui'); draw=os.path.abspath('adapters/render-gpui/target/debug/draw-models')
C='src/routes/login.tsx#LoginCard'
END={'to':'list.scrollTo({top:list.scrollHeight,behavior:"instant"});','setter':'list.scrollTop=400;','none':''}
V={'recorded-place':(False,'to'),'setter':(False,'setter'),'text-rows':(True,'to'),'control-not-scrolled':(False,'none')}
SIZES=[(390,844),(1440,920)]; jobs=[]
inputs={"version":1,"defaultState":"default","states":{"default":{"slots":{},"expressions":{},"environment":{"language":"en-US","resources":{},"scrollbar":{"type":"overlay"}},"execution":{"url":"/demo"}}}}
for n,(text,end) in V.items():
    d=f'{S}/{T}/{n}'; os.makedirs(d+'/project/dist/assets',exist_ok=True); os.makedirs(d+'/model')
    open(d+'/project/dist/index.html','w').write('<!doctype html><html><head><title>fixture</title></head><body><div id="root"></div><script type="module" src="/assets/index.js"></script></body></html>')
    open(d+'/project/dist/assets/index.js','w').write('''const style=document.createElement('style');
style.textContent='body{margin:0;font:16px/24px sans-serif} .list{height:200px;width:300px;overflow:auto;position:relative;background:#eeeeee;scrollbar-width:none} .row{height:60px;box-sizing:border-box;border-bottom:1px solid #999999;padding:8px}';
document.head.appendChild(style);
const root=document.createElement('main');root.setAttribute('data-dui-component','%s');document.body.appendChild(root);
const list=document.createElement('div');list.className='list';list.id='list';root.appendChild(list);
const colours=['#d0e0ff','#c0f0c0','#ffe0a0','#ffc0c0','#e0c0ff','#a0e0e0','#ffff90','#c0c0c0','#80b0ff','#ff8080'];
for(let i=1;i<=10;i++){const row=document.createElement('div');row.className='row';row.id='row'+i;row.style.backgroundColor=colours[i-1];%slist.append(row)}
%s
'''%(C,"row.textContent='Message '+i;" if text else '',END[end]))
    open(d+'/model/source-model.json','w').write(open(S+'/model.json').read())
    json.dump({"projectRoot":d+'/project'},open(d+'/model/snapshot.json','w')); json.dump(inputs,open(d+'/inputs.json','w'))
    srv=http.server.ThreadingHTTPServer(('127.0.0.1',0),functools.partial(http.server.SimpleHTTPRequestHandler,directory=d+'/project/dist')); threading.Thread(target=srv.serve_forever,daemon=True).start()
    for w,h in SIZES:
        o=f'{d}/{w}'; os.makedirs(o)
        r=subprocess.run([dui,'expand',d+'/model/source-model.json','--component',C,'--inputs',d+'/inputs.json','--width',str(w),'--height',str(h),'--out',o+'/expanded.json','--execute','--execution-report',o+'/report.json'],capture_output=True,text=True,timeout=300)
        print(n,w,'expand',r.returncode,r.stderr[-300:])
        m=json.load(open(o+'/report.json'))['measurementReads']
        print('   reads',[(x['api'],x['status']) for x in m['reads']],'moved',m['elementScrollMoved'],'unresolved',m['unresolvedScrolls'])
        r=subprocess.run(['google-chrome','--headless=new','--no-sandbox','--hide-scrollbars','--force-device-scale-factor=1',f'--window-size={w},{h}','--virtual-time-budget=2000',f'--screenshot={o}/chrome.png',f'http://127.0.0.1:{srv.server_port}/'],capture_output=True,text=True,timeout=120)
        print('   chrome',r.returncode,os.path.exists(o+'/chrome.png'))
        jobs.append(f'{o}/expanded.json\t{o}/dui.png\t{w}\t{h}')
open(S+'/'+T+'/jobs.tsv','w').write('\n'.join(jobs))
r=subprocess.run([draw,S+'/'+T+'/jobs.tsv'],capture_output=True,text=True,timeout=900); print('draw',r.returncode,r.stderr[-800:])
from PIL import Image
for n in V:
    for w,h in SIZES:
        try:
            a,b=[Image.open(f'{S}/{T}/{n}/{w}/{x}.png').convert('RGB') for x in('dui','chrome')]
            px=lambda i:['#%02x%02x%02x'%i.getpixel((280,y)) for y in(20,80,140,195)]
            print(n,w,a.size,b.size,'dui',px(a),'chrome',px(b))
            p=Image.new('RGB',(620,200),'white'); p.paste(a.crop((0,0,300,200)),(0,0)); p.paste(b.crop((0,0,300,200)),(320,0)); p.save(f'{S}/{n}-{w}-{T}-dui-left-chrome-right.png')
        except Exception as e: print(n,w,repr(e))
PY
python3 -c 'import PIL' 2>/dev/null || sudo apt-get install -y python3-pil >/dev/null
set -o pipefail
build() { cargo build --locked -p dui 2>&1 | tail -2; cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target 2>&1 | tail -2; }
build; export LABEL=after; /usr/bin/python3 "$S/run.py" 2>&1 | tee "$OUT/after.txt"
cargo test --locked -p dui --bin dui scroll_places 2>&1 | tee "$OUT/unit.txt" | tail -20
cargo test --locked -p dui --test browserless_expand_cli scroll 2>&1 | tee "$OUT/cli.txt" | tail -20
cargo test --locked -p dui --test followed_page scrolled_list 2>&1 | tee "$OUT/followed.txt" | tail -20
cargo clippy --locked -p dui -p dui-layout -p dui-layout-reads --all-targets -- -D warnings 2>&1 | tee "$OUT/clippy.txt" | tail -20
sed -i '/place_scrolled_elements(&mut expanded.model/d' crates/dui/src/browserless_expand/prepare/layout_bridge.rs
build; export LABEL=before; /usr/bin/python3 "$S/run.py" 2>&1 | tee "$OUT/before.txt"
