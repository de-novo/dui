#!/usr/bin/env python3
"""Generate rules/render/ios.json in the shared render-column shape."""
import json
from pathlib import Path
ROOT=Path(__file__).resolve().parents[3]
ADAPTER=ROOT/'adapters/render-ios'

SECONDARY_ALIGNMENT_PROPERTIES = ("justifyItems", "justifySelf", "alignSelf", "alignContent")

def native_mapping(cell):
    if cell == "style.width=length:px":
        return "SwiftUI .frame(width:) for width and .offset for absolute fixture placement; no custom adapter layout"
    if cell == "style.height=length:px":
        return "SwiftUI .frame(height:) for height and .offset for absolute fixture placement; no custom adapter layout"
    if cell == "style.background=color":
        return "SwiftUI .background Color plus .frame and .offset for absolute fixture geometry; no custom adapter layout"
    if cell.startswith("style.justifyItems="):
        value = cell.split("=", 1)[1]
        return f"shared dui-layout computes justifyItems:{value} inline placement and IOSSharedLayoutView paints the precomputed boxes; SwiftUINativeModelView mirrors grid-cell placement"
    if cell.startswith("style.justifySelf="):
        value = cell.split("=", 1)[1]
        return f"shared dui-layout computes justifySelf:{value} inline override and IOSSharedLayoutView paints the precomputed boxes; SwiftUINativeModelView mirrors per-cell placement"
    if cell.startswith("style.alignSelf="):
        value = cell.split("=", 1)[1]
        return f"shared dui-layout computes alignSelf:{value} cross-axis override and IOSSharedLayoutView paints the precomputed boxes; DuiFlexLayout mirrors per-child cross alignment"
    if cell.startswith("style.alignContent="):
        value = cell.split("=", 1)[1]
        return f"shared dui-layout computes alignContent:{value} wrapped-line distribution and IOSSharedLayoutView paints the precomputed boxes; DuiFlexLayout mirrors wrapped-line distribution"
    return "SwiftUI native layout and rendering; no custom adapter layout"

def main():
    web=json.load(open(ROOT/'rules/render/web.json'))
    old=json.load(open(ROOT/'rules/render/ios.json')) if (ROOT/'rules/render/ios.json').exists() else {}
    old_records={r['cell']:r for r in old.get('records',[])}
    old_cells={c['cell']:c for c in old.get('cells',[])}
    proof=json.load(open(ADAPTER/'proof-report.json')) if (ADAPTER/'proof-report.json').exists() else {'cells':{}}
    web_secondary=[
        entry['cell']
        for entry in web['cells']
        if any(entry['cell'].startswith(f'style.{prop}=') for prop in SECONDARY_ALIGNMENT_PROPERTIES)
    ]
    target_order=[c['cell'] for c in old.get('cells',[])] if old_cells else [entry['cell'] for entry in web['cells']]
    for cell in web_secondary:
        if cell not in old_cells:
            target_order.append(cell)
    cells=[]
    for cell in target_order:
        oldr=old_records.get(cell,{})
        prior_status=oldr.get('status')
        prior_evidence=oldr.get('evidence',{}).get('result')
        prior_reason=old_cells.get(cell,{}).get('reason')
        value=cell.split('=',1)[1] if '=' in cell else ''
        prop=cell.split('=',1)[0].split('.',1)[-1] if cell.startswith('style.') else cell
        supported=proof.get('cells',{}).get(cell,{}).get('result')=='pass'
        if supported:
            out={
              'cell':cell,
              'status':'supported',
              'mapping':native_mapping(cell),
              'fixture':f'adapters/render-ios/fixtures/{cell}.json',
              'check':f'python3 adapters/render-ios/tools/prove.py --cell {cell}',
            }
        else:
            if prior_reason in {'assertion-failed','placeholder-only','partial','platform-lacks','not-implemented'}: reason=prior_reason
            elif prior_reason == 'no-official-renderer-proof': reason='not-implemented'
            elif prior_evidence=='fail': reason='assertion-failed'
            elif value=='unresolved': reason='placeholder-only'
            elif prop in SECONDARY_ALIGNMENT_PROPERTIES and value=='baseline': reason='platform-lacks'
            elif prior_status in ('approximate','lossy'): reason='partial'
            elif cell.startswith('role.'): reason='not-implemented'
            elif prop in {'backdropBlur','verticalAlign','borderCollapse','fontOpticalSize','isolation','boxShadow'}: reason='platform-lacks'
            else: reason='not-implemented'
            out={'cell':cell,'status':'unsupported','reason':reason}
        cells.append(out)
    column={
      'schemaVersion':1,
      'platform':'ios',
      'renderer':old.get('renderer') or {
        'name':'SwiftUI/UIKit/Core Graphics on iPhone Simulator',
        'version':'iOS 26.5 Simulator; Xcode 26.6 Swift 6.3.3',
        'environment':'iPhone 17 Pro Simulator; xcrun simctl PNG capture at device scale factor 3; fixture font scale 1.5; locked proof viewports 390x844 and 1440x920'
      },
      'sourceModelCommit':old.get('sourceModelCommit') or web['sourceModelCommit'],
      'cells':cells,
    }
    (ROOT/'rules/render/ios.json').write_text(json.dumps(column,indent=2)+'\n')
    from collections import Counter
    print('cells',len(cells),'status',Counter(c['status'] for c in cells),'reasons',Counter(c.get('reason') for c in cells))
if __name__=='__main__': main()
