from common import browser, picture, save
import json
from pathlib import Path

data = json.loads(Path("candidates.json").read_text())
cases = data["cases"]
rows = []
for width in [390, 1440]:
    inputs = [[r["style"], r["compiled"]] for r in cases]
    colors = browser(
        data["html"] + '<style id="sheet"></style>',
        f"const inputs={json.dumps(inputs)};"
        + """
    result.textContent=JSON.stringify(inputs.map(pair=>pair.map(css=>{sheet.textContent=css;let c=getComputedStyle(probe).color;return '#'+c.match(/\d+/g).slice(0,3).map(v=>(+v).toString(16).padStart(2,'0')).join('')})))""",
        width,
    )
    for row, (ref, compiled) in zip(cases, colors, strict=True):
        rows.append(
            {**row, "viewport": width, "reference": ref, "compiledChrome": compiled}
        )
    subset = [
        r
        for r in rows
        if r["viewport"] == width
        and r["reverse"]
        and r["layers"]
        and not r["important"]
    ]
    panels = []
    for label, key in [
        ("Chrome reference", "reference"),
        ("Lightning CSS + Chrome", "compiledChrome"),
        ("Independent matcher + layer order", "layerAware"),
    ]:
        panels.append(
            (
                label,
                "".join(
                    f'<span title="{r["sel"]}" style="display:inline-block;width:20px;height:24px;background:{r[key] or "#bbb"};margin:1px"></span>'
                    for r in subset
                ),
            )
        )
    picture("cascade", width, panels)
save("cascade", rows)
