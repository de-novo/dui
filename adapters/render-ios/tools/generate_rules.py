#!/usr/bin/env python3
"""Generate rules/render/ios.json in the shared render-column shape."""
import json
from pathlib import Path
ROOT=Path(__file__).resolve().parents[3]
ADAPTER=ROOT/'adapters/render-ios'

def main():
    web=json.load(open(ROOT/'rules/render/web.json'))
    old=json.load(open(ROOT/'rules/render/ios.json')) if (ROOT/'rules/render/ios.json').exists() else {}
    old_records={r['cell']:r for r in old.get('records',[])}
    proof=json.load(open(ADAPTER/'proof-report.json')) if (ADAPTER/'proof-report.json').exists() else {'cells':{}}
    cells=[]
    for entry in web['cells']:
        cell=entry['cell']
        oldr=old_records.get(cell,{})
        prior_status=oldr.get('status')
        prior_evidence=oldr.get('evidence',{}).get('result')
        value=cell.split('=',1)[1] if '=' in cell else ''
        prop=cell.split('=',1)[0].split('.',1)[-1] if cell.startswith('style.') else cell
        supported=proof.get('cells',{}).get(cell,{}).get('result')=='pass'
        if supported:
            out={
              'cell':cell,
              'status':'supported',
              'mapping':'SwiftUI/UIKit/Core Graphics mapping with strict two-viewport exact-geometry proof',
              'fixture':f'adapters/render-ios/fixtures/{cell}.json',
              'check':f'python3 adapters/render-ios/tools/prove.py --cell {cell}',
            }
        else:
            if prior_evidence=='fail': reason='assertion-failed'
            elif value=='unresolved': reason='placeholder-only'
            elif prior_status in ('approximate','lossy'): reason='partial'
            elif cell.startswith('role.'): reason='not-implemented'
            elif prior_status=='supported': reason='no-official-renderer-proof'
            elif prop in {'backdropBlur','verticalAlign','borderCollapse','fontOpticalSize','isolation','boxShadow'}: reason='platform-lacks'
            else: reason='no-official-renderer-proof'
            out={'cell':cell,'status':'unsupported','reason':reason}
        cells.append(out)
    column={
      'schemaVersion':1,
      'platform':'ios',
      'renderer':{
        'name':'SwiftUI/UIKit/Core Graphics on iPhone Simulator',
        'version':'iOS 26.5 Simulator; Xcode 26.6 Swift 6.3.3',
        'environment':'iPhone 17 Pro Simulator; xcrun simctl PNG capture at device scale factor 3; fixture font scale 1.5; locked proof viewports 390x844 and 1440x920'
      },
      'sourceModelCommit':web['sourceModelCommit'],
      'cells':cells,
    }
    (ROOT/'rules/render/ios.json').write_text(json.dumps(column,indent=2)+'\n')
    from collections import Counter
    print('cells',len(cells),'status',Counter(c['status'] for c in cells),'reasons',Counter(c.get('reason') for c in cells))
if __name__=='__main__': main()
