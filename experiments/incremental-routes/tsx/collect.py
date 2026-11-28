"""Collect measured rows only after their source-model and mounted-marker audits finish."""
import json
import math
import statistics
import sys
from pathlib import Path

from PIL import Image, ImageDraw

root=Path(sys.argv[1])
dest=root/'evidence'
dest.mkdir(exist_ok=True)
rows=[]
for app in ('admin','store'):
    for lane in ('full','shard','direct'):
        raw=None
        for width in (1440,390):
            tag='direct' if lane=='direct' else 'measured'
            mode='shard' if lane=='direct' else lane
            if app=='store' and lane=='full' and width==390 and (root/'artifacts/retry/store-full/result.json').exists():
                tag='retry'
            folder=root/'artifacts'/tag/f'{app}-{mode}'
            result=json.loads((folder/'result.json').read_text())
            source=next(row for row in result['rows'] if row['width']==width)
            samples=source['samples']
            assert len(samples)==10
            assert all(s['visible'] and s['paired'] and s['audit']['exact'] and s['audit']['routeExact'] for s in samples), (app,lane,width)
            if lane!='full':
                assert all(s['affectedScreens']==s['audit']['expectedScreens'] and s['routeMode']=='shard' and not s.get('fallback') for s in samples)
            if raw is None: raw={k:v for k,v in result.items() if k not in ('rows','streamExact')}
            assert raw['modelSha256']==result['modelSha256']
            raw.setdefault('rows',[]).append(source)
            def quant(key):
                values=sorted(s[key] for s in samples)
                return {'median':statistics.median(values),'p95':values[math.ceil(len(values)*.95)-1]}
            rows.append({
                'app':app,'lane':lane,'width':width,'n':len(samples),
                'within66':sum(s['totalMs']<=66 for s in samples),
                'firstMs':samples[0]['totalMs'],
                'totalMs':quant('totalMs'),'extractMs':quant('extractMs'),
                'parseToDomMs':quant('parseToDomMs'),'domToSecondRafMs':quant('domToSecondRafMs'),
                'parsedFiles':sorted({s['parsedFiles'] for s in samples}),
                'renderCalls':sorted({s['renderCalls'] for s in samples}),
                'wireBytes':quant('wireBytes'),
                'exactModels':sum(s['audit']['exact'] for s in samples),
                'exactRouteProjections':sum(s['audit']['routeExact'] for s in samples),
            })
        raw['lane']=lane
        (dest/f'{app}-{lane}.json').write_text(json.dumps(raw,indent=2)+'\n')

for width in (1440,390):
    w=450 if width==1440 else 265
    h=round(w*(920 if width==1440 else 844)/width)
    sheet=Image.new('RGB',(3*w,2*(h+25)),'white')
    draw=ImageDraw.Draw(sheet)
    for y,app in enumerate(('admin','store')):
        for x,lane in enumerate(('full','shard','direct')):
            tag='direct' if lane=='direct' else 'measured'
            if app=='store' and lane=='full' and width==390 and (root/'artifacts/retry/store-full/result.json').exists():tag='retry'
            mode='shard' if lane=='direct' else lane
            im=Image.open(root/'artifacts'/tag/f'{app}-{mode}'/f'visible-{width}.png')
            assert im.width==width
            draw.text((x*w+4,y*(h+25)+6),f'{app} / {lane} / {width}',fill='black')
            sheet.paste(im.resize((w,h),Image.Resampling.LANCZOS),(x*w,y*(h+25)+25))
    sheet.save(dest/f'visible-{width}.png')

for dataset in ['pilot','fastpilot']:
    if not (root/'artifacts'/dataset).exists():continue
    trial={}
    for app in ('admin','store'):
        trial[app]=json.loads((root/'artifacts'/dataset/f'{app}-shard/result.json').read_text())['rows']
    (dest/f'{dataset}.json').write_text(json.dumps(trial,indent=2)+'\n')
(dest/'fallback.json').write_bytes((root/'artifacts/fallback.json').read_bytes())
(dest/'summary.json').write_text(json.dumps(rows,indent=2)+'\n')
