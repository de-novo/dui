#!/usr/bin/env python3
"""Generate rules/render/ios.json from derived cells and Simulator assertion results."""
import json, sys, hashlib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[3]
ADAPTER=ROOT/'adapters/render-ios'

def load_results():
    rows={}
    for path in sorted((ADAPTER/'build').glob('full-captures*/results.json')):
        try: data=json.load(open(path))
        except Exception: continue
        for row in data.get('results',[]): rows[row['cell']]=row
    return rows

def field_path(cell):
    if cell.startswith('style.'):
        prop=cell.split('=',1)[0].split('.',1)[1]
        return f'$.components[*].root..style[?(@.property=="{prop}")].value'
    if cell.startswith('when.'): return '$.components[*].root..style[*].when'
    if cell=='node.layer': return '$.components[*].root..layer'
    if cell.startswith('role.'): return '$.components[*].root..role'
    if cell.startswith('motion.'): return '$.motion[*]'
    return '$'

def classify(cell,result):
    prop=cell.split('=',1)[0].split('.',1)[-1] if cell.startswith('style.') else cell
    value=cell.split('=',1)[1] if '=' in cell else ''
    errors='; '.join((result or {}).get('errors') or ['not run'])
    passed=bool(result and result.get('ok'))

    # Universal provenance forms are never promoted to full support from a single visual probe:
    # inheritance/token resolution is implemented, but the generic fixture cannot prove every
    # property-specific downstream semantic.
    if cell.endswith('=unresolved'):
        return 'lossy','unresolved-preserved','placeholder-or-fallback','semantic','The source fact is unresolved, so only the unresolved state can be shown.'
    if cell.endswith('=inherit') or cell.endswith('=token'):
        return 'lossy','parsed','computed-value-attempted','partial','The inheritance/token input is valid, but this generic probe does not prove the complete property-specific semantic.'
    if 'renderer did not become ready' in errors:
        return 'unrenderable','model-decoded-or-host-crash','host-crashed-before-frame','total','The host did not produce a new frame for this fixture.'

    # These are browser/CSS concepts with no exact native iOS primitive. Passing simple pixel
    # probes is evidence for the implemented composition, but not proof of full CSS semantics.
    approximate_props={'gridTemplateColumns','gridTemplateRows','gridColumnStart','gridColumnSpan','gridRowStart','gridRowSpan','borderCollapse','verticalAlign','backdropBlur','boxShadow','isolation','fontOpticalSize'}
    approximate_values={
        'display':{'grid','inline-grid','contents','table','table-cell','table-row','list-item'},
        'borderStyle':{'double','groove','ridge','inset','outset'},
        'borderTopStyle':{'double','groove','ridge','inset','outset'},
        'borderRightStyle':{'double','groove','ridge','inset','outset'},
        'borderBottomStyle':{'double','groove','ridge','inset','outset'},
        'borderLeftStyle':{'double','groove','ridge','inset','outset'},
        'position':{'sticky'},
    }
    if prop in approximate_props or value in approximate_values.get(prop,set()):
        if passed:
            return 'approximate','parsed','approximate-platform-composition','partial','Native iOS lacks this exact CSS primitive; the simple cell passed through a documented composition.'
        return 'not-implemented','parsed','approximation-not-proven','partial','The platform composition exists at most partially and this cell did not pass pixel proof.'
    if cell.startswith('role.'):
        # The adapter draws role-bearing boxes but does not yet embed the corresponding UIKit
        # control semantics/accessibility behavior. Pixel-only proof is therefore insufficient.
        return 'not-implemented','parsed','native-role-semantics-not-implemented','semantic','Role-bearing boxes draw, but native UIKit control semantics and accessibility behavior are not yet implemented.'
    if passed:
        return 'supported','native-pass','drawn-and-asserted','none','No loss detected by the cell assertion.'
    return 'not-implemented','parsed','no-proven-platform-drawing','full','The adapter does not yet have passing pixel evidence for this value.'

def main():
    cells=json.load(open(ADAPTER/'fixtures/manifest.json'))['cells']
    results=load_results()
    records=[]
    for row in cells:
        cell=row['cell']; result=results.get(cell)
        status,read,draw,losscode,lossdetail=classify(cell,result)
        value=cell.split('=',1)[1] if '=' in cell else cell.split('.',1)[-1]
        capture_path=(result or {}).get('capture','')
        sha256=None
        if capture_path:
            capture_file=ROOT/capture_path
            if capture_file.exists(): sha256=hashlib.sha256(capture_file.read_bytes()).hexdigest()
        rec={
            'cell':cell,
            'fieldPath':field_path(cell),
            'value':value,
            'status':status,
            'read':{'code':read,'detail':'schema-v1 fixture validates through dui-core'},
            'draw':{'code':draw,'detail':'SwiftUI/UIKit/Core Graphics rendering on the iOS Simulator'},
            'loss':{'code':losscode,'detail':lossdetail},
            'capability':{'required':False,'available':True,'name':'ios-simulator-official-renderer'},
            'fallback':{'kind':'none' if status=='supported' else 'placeholder','detail':'supported cells are drawn directly; unproven cells remain explicit rather than being silently substituted'},
            'evidence':{
                'capture':capture_path,
                'assertion':'manifest.json pixel assertions evaluated by adapters/render-ios/tools/check.py',
                'result':'pass' if result and result.get('ok') else ('fail' if result else 'not-run')
            }
        }
        if sha256:
            rec['evidence']['sha256']=sha256
            rec['evidence']['width']=1206
            rec['evidence']['height']=2622
        if result and result.get('errors'): rec['notes']='; '.join(result['errors'][:2])
        records.append(rec)
    out={'schemaVersion':1,'platform':'ios','renderer':'SwiftUI/UIKit/Core Graphics on iPhone Simulator','sourceModelSchema':1,'records':records}
    path=ROOT/'rules/render/ios.json'
    path.write_text(json.dumps(out,indent=2)+'\n')
    counts={}
    evidence={'pass':0,'fail':0,'not-run':0}
    for r in records:
        counts[r['status']]=counts.get(r['status'],0)+1
        evidence[r['evidence']['result']]+=1
    print('records',len(records),'status',counts,'evidence',evidence)

if __name__=='__main__': main()
