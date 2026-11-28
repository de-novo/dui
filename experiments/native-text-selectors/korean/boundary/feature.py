from font import f,hb,Path,json
s='한글 글꼴과 화면'
font=hb.Font(hb.Face(Path('Korean.ttf').read_bytes()));font.scale=(1536,1536)
rows=[]
for tag in ['default']+sorted({r.FeatureTag for r in f['GSUB'].table.FeatureList.FeatureRecord}):
 b=hb.Buffer();b.add_str(s);b.guess_segment_properties();hb.shape(font,b,{} if tag=='default' else {tag:False})
 rows.append(dict(disabled=tag,glyphs=[g.codepoint for g in b.glyph_infos],width=sum(p.x_advance for p in b.glyph_positions)/64))
Path('feature.json').write_text(json.dumps(rows))
