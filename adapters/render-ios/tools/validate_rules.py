#!/usr/bin/env python3
import json,sys
from pathlib import Path
ROOT=Path(__file__).resolve().parents[3]
def main():
 d=json.load(open(ROOT/'rules/render/ios.json'))
 reasons={'not-implemented','partial','platform-lacks','no-official-renderer-proof','assertion-failed','placeholder-only'}
 if d.get('schemaVersion')!=1 or d.get('platform')!='ios': return 'bad schemaVersion/platform'
 if not isinstance(d.get('renderer'),dict) or not all(d['renderer'].get(k) for k in ('name','version','environment')): return 'bad renderer'
 if not isinstance(d.get('sourceModelCommit'),str) or len(d['sourceModelCommit'])!=40: return 'bad sourceModelCommit'
 cells=d.get('cells')
 if not isinstance(cells,list) or not cells: return 'missing cells'
 seen=set()
 for i,c in enumerate(cells):
  if set(c)-{'cell','status','reason','mapping','fixture','check'}: return f'extra keys at {i}'
  if not c.get('cell') or c['cell'] in seen: return f'bad/duplicate cell at {i}'
  seen.add(c['cell'])
  if c.get('status')=='supported':
   if 'reason' in c or not all(c.get(k) for k in ('mapping','fixture','check')): return f'bad supported cell {c["cell"]}'
  elif c.get('status')=='unsupported':
   if c.get('reason') not in reasons: return f'bad unsupported reason {c["cell"]}'
  else: return f'bad status {c.get("cell")}'
 print(f'render-ios rules: {len(cells)} cells structurally valid')
 return 0
if __name__=='__main__':
 r=main(); print(r,file=sys.stderr) if isinstance(r,str) else None; sys.exit(1 if isinstance(r,str) else r)
