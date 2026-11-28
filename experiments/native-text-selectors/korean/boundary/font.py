import json,re
from pathlib import Path
import uharfbuzz as hb
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from hashlib import sha256
assert sha256(Path('kr.ttf').read_bytes()).hexdigest()=='194018e6b2b293a7964f037b25c0249ce1418bc9ab3c971060a03aa57861e252'
f=TTFont('kr.ttf',recalcTimestamp=False)
f=instantiateVariableFont(f,{'wght':400},inplace=True);f.save('Korean.ttf')
if __name__=='__main__':
 rows=[]
 for size in [17,24]:
  font=hb.Font(hb.Face(Path('Korean.ttf').read_bytes()));font.scale=(size*64,size*64)
  for s in ['한글 글꼴과 화면','한 한','한  한','한\u00a0한','한 한 ','한 A','A 한','A A','서울 2026 Seoul']:
   for script in ['auto','Hang','Latn','Zyyy']:
    for kern in [True,False]:
     def shape(text):
      b=hb.Buffer();b.add_str(text);b.guess_segment_properties()
      if script!='auto':b.script=script
      hb.shape(font,b,{'kern':kern})
      return [[i.codepoint,p.x_advance/64] for i,p in zip(b.glyph_infos,b.glyph_positions)]
     runs=shape(s);pieces=[g for word in re.split(r'([ \u00a0]+)',s) if word for g in shape(word)]
     rows.append(dict(size=size,text=s,script=script,kern=kern,whole=runs,split=pieces))
 Path('font.json').write_text(json.dumps(rows))
