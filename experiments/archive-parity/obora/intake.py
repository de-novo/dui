"""Stage public static login markup and styles for a real, offline dui HTML map."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from html import escape
from html.parser import HTMLParser
from pathlib import Path
import json
import re
import sys
from urllib.parse import urljoin, urlsplit
from subprocess import check_output

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
origin = 'https://app.obora.me/login'
font_prefix = 'https://cdn.jsdelivr.net/gh/orioncactus/pretendard@v1.3.9/'
def get(url):
    if url != origin and not url.startswith(('https://app.obora.me/assets/', font_prefix)):
        raise ValueError('unrecognized asset origin')
    data = check_output(["curl", "-fsSL", "--max-time", "40", "--max-filesize", "6000000", url])
    if len(data) > 6_000_000:
        raise ValueError('asset too large')
    return data

class Intake(HTMLParser):
    def __init__(self):
        super().__init__()
        self.output = []
        self.text = []
        self.skip = False
        self.sheets = []
    def handle_starttag(self, name, attrs):
        attrs = dict(attrs)
        if name == 'script':
            self.skip = True
        if self.skip or name == 'meta':
            return
        if name == 'link':
            if attrs.get('rel') == 'stylesheet':
                self.sheets.append(urljoin(origin, attrs['href']))
                self.output.append('<link rel="stylesheet" href="style.css">')
            return
        safe = []
        for k, v in attrs.items():
            if k.startswith('on') or k in ('nonce','action','srcdoc','integrity','src') or (k == 'value' and name != 'option'):
                continue
            safe.append(k if v is None else k+'="'+escape(v, quote=True)+'"')
        self.output.append('<'+' '.join([name,*safe])+'>')
    def handle_endtag(self,name):
        if name == 'script':
            self.skip=False
        elif not self.skip:
            self.output.append('</'+name+'>')
    def handle_data(self,data):
        if not self.skip:
            self.output.append(escape(data))
            self.text.append(data)

html=Path(sys.argv[2]).read_bytes() if len(sys.argv)>2 else get(origin)
parser=Intake()
parser.feed(html.decode())
assert len(parser.sheets)==1
(out/'index.html').write_text('<!doctype html>'+''.join(parser.output))
css=get(parser.sheets[0]).decode()
pattern=r'@import\s+["\']([^"\']+)["\'];'
imports=re.findall(pattern,css)
assert len(imports)==1
font_url=imports[0]
font_css=get(font_url).decode()
points={ord(c) for c in ''.join(parser.text)}|set(range(32,127))
fonts={}
def localize(rule):
    ur=re.search(r'unicode-range:\s*([^;}]+)',rule,re.I)
    if ur:
        ranges=[s.strip()[2:].split('-') for s in ur[1].split(',')]
        if not any(int(r[0],16)<=c<=int(r[-1],16) for r in ranges for c in points):return ''
    def replace(match):
        remote=urljoin(font_url,match[1].strip('"\''))
        filename=re.sub('[^a-zA-Z0-9_.-]','_',urlsplit(remote).path.rsplit('/',1)[1])
        fonts[filename]=remote
        return 'url('+filename+')'
    return re.sub(r'url\(([^)]+)\)',replace,rule)
faces='\n'.join(filter(None,(localize(m) for m in re.findall(r'@font-face\s*\{[^}]+\}',font_css,re.I))))
def download(item):
    filename,url=item
    (out/filename).write_bytes(get(url))
with ThreadPoolExecutor(max_workers=4) as pool:list(pool.map(download,fonts.items()))
(out/'style.css').write_text(faces+'\n'+re.sub(pattern,'',css))
(out/'fonts.css').write_text(faces)
print(json.dumps(dict(htmlSHA256=sha256(html).hexdigest(),cssSHA256=sha256(css.encode()).hexdigest(),
    sourceCSS=parser.sheets[0],fontSubsetCount=len(fonts),fontsCSS=font_url)))
