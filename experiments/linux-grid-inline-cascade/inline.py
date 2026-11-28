from common import browser, picture, save
from PIL import ImageFont
from itertools import product
from pathlib import Path
import json, html

fontdir = Path("/usr/share/fonts/truetype/dejavu")
texts = [
    "AVATAR office affine WA To AV",
    "Café déjà vu naïve façade été",
    "alpha bold office next wrapped words",
]
rows = []
for viewport in [390, 1440]:
    cases = list(
        product([viewport * 0.33, viewport * 0.57], [15, 19], range(3), [0, 1])
    )
    refs = browser(
        "",
        f"const cases={json.dumps(cases)},texts={json.dumps(texts)};"
        + """
    result.textContent=JSON.stringify(cases.map(([w,size,id,mixed])=>{
      const host=document.createElement('div');host.style.cssText='display:flow-root;font-family:DejaVu Sans;font-size:'+size+'px;line-height:28px;width:'+w+'px';
      document.body.prepend(host);let prev=document.createElement('div');prev.style.cssText='height:14px;margin-bottom:11px';host.append(prev);
      let p=document.createElement('div');p.style.marginTop='7px';host.append(p);
      const words=texts[id].split(' '),nodes=[];
      words.forEach((word,i)=>{if(i)p.append(' ');let el=document.createElement('span');if(mixed&&i%2)el.style.fontWeight='bold';el.textContent=word;p.append(el);nodes.push(el)});
      let box=p.getBoundingClientRect(),first=nodes[0].getBoundingClientRect();
      const r={top:box.top,height:box.height,words:nodes.map(el=>{let b=el.getBoundingClientRect();return [b.x,(b.top-first.top)/28,b.width]})};host.remove();return r
    }))""",
        viewport,
    )
    panels = []
    for case, ref in zip(cases, refs, strict=True):
        w, size, idx, mixed = case
        for scale in [1, 4]:
            fonts = [
                ImageFont.truetype(str(fontdir / f), size * scale)
                for f in ["DejaVuSans.ttf", "DejaVuSans-Bold.ttf"]
            ]
            space = fonts[0].getlength(" ") / scale
            words = texts[idx].split()
            lines = []
            x = 0
            line = 0
            actual = []
            for i, word in enumerate(words):
                font = fonts[bool(i % 2 and mixed)]
                width = font.getlength(word) / scale
                pos = x + space if x else 0
                if x and pos + width > w:
                    pos = 0
                    line += 1
                actual.append([pos, line, width])
                x = pos + width
            err = max(
                max(abs(a[0] - b[0]), 28 * abs(a[1] - b[1]), abs(a[2] - b[2]))
                for a, b in zip(actual, ref["words"])
            )
            height = 28 * (line + 1)
            err = max(err, abs(ref["height"] - height), abs(ref["top"] - 25))
            rows.append(
                dict(
                    viewport=viewport,
                    case=case,
                    scale=scale,
                    error=err,
                    wrapMatch=[a[1] for a in actual] == [a[1] for a in ref["words"]],
                    reference=ref,
                    actual=actual,
                )
            )
            if case == (viewport * 0.33, 19, 2, 1):

                def draw(records):
                    return (
                        '<div style="position:relative;height:140px">'
                        + "".join(
                            f'<span style="position:absolute;left:{x}px;top:{y * 28}px;font:{("bold " if i % 2 else "")}19px DejaVu Sans">{html.escape(word)}</span>'
                            for i, ((x, y, _), word) in enumerate(zip(records, words))
                        )
                        + "</div>"
                    )

                if scale == 1:
                    panels.append(
                        ("Chrome measured word positions", draw(ref["words"]))
                    )
                panels.append((f"FreeType / RAQM at {scale}×", draw(actual)))
    picture("inline", viewport, panels)
save("inline", rows)
