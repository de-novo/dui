from common import browser, picture, save
from itertools import product
import json, subprocess

modes = ["1fr 2fr 1fr", "72.5px 1fr 2fr", "25% 2fr 1fr"]
rows = []
for viewport in [390, 1440]:
    cases = list(
        product([viewport - 32, viewport * 0.67], [0, 7.5, 18], range(3), range(2))
    )
    oracle = browser(
        '<div id="grid"></div>',
        f"const cases={json.dumps(cases)},modes={json.dumps(modes)};"
        + """
    result.textContent=JSON.stringify(cases.map(([w,g,m,s])=>{
      grid.style.cssText='display:grid;width:'+w+'px;gap:'+g+'px;grid-template-columns:'+modes[m];
      grid.replaceChildren();for(let i=0;i<5;i++){let el=document.createElement('i');el.style.height=(21+i*2)+'px';if(i==0&&s)el.style.gridColumn='span 2';grid.append(el)}
      return Array.from(grid.children).flatMap(el=>{let b=el.getBoundingClientRect();return [b.x,b.y,b.width,b.height]})
    }))""",
        viewport,
    )
    panels = []
    for rounding in [0, 1]:
        payload = "".join(
            " ".join(map(str, (*case, rounding))) + "\n" for case in cases
        )
        outputs = subprocess.check_output(
            ["target/release/grid"], input=payload, text=True
        ).splitlines()
        for case, ref, line in zip(cases, oracle, outputs, strict=True):
            actual = list(map(float, line.split()))
            rows.append(
                dict(
                    viewport=viewport,
                    case=case,
                    rounding=rounding,
                    error=max(abs(x - y) for x, y in zip(ref, actual, strict=True)),
                    reference=ref,
                    actual=actual,
                )
            )
            if case == (viewport * 0.67, 7.5, 2, 1):

                def draw(values):
                    return (
                        '<div style="position:relative;height:110px">'
                        + "".join(
                            f'<i style="position:absolute;background:{["#225789", "#b45431"][i % 2]};left:{x}px;top:{y}px;width:{w}px;height:{h}px"></i>'
                            for i, (x, y, w, h) in enumerate(zip(*[iter(values)] * 4))
                        )
                        + "</div>"
                    )

                if not rounding:
                    panels.append(("Chrome reference rectangles", draw(ref)))
                panels.append(
                    ("Taffy " + ("rounded" if rounding else "fractional"), draw(actual))
                )
    picture("grid", viewport, panels)
save("grid", rows)
