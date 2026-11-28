from common import browser, picture, save
import json, subprocess

html = '<main class="theme"><section><i data-key="a" class="tag"></i><b data-key="b" class="tag hot" data-state="ON"></b><em data-key="c"></em><b data-key="d" class="tag"></b></section></main>'
selectors = [
    ".tag",
    ".hot",
    "section > b",
    "i + b",
    "i ~ b",
    ":is(.hot,#absent)",
    ":where(.hot)",
    ":not(.hot)",
    "section:has(i) > b",
    ".theme > b",
    ":nth-child(2 of .tag)",
    ":nth-last-child(1 of .tag)",
    ":not(:where(.hot,em))",
    '[data-state="on" i]',
    ":has(+ .hot)",
    ":has(~ em)",
    ":is(:nth-child(odd), :last-child)",
    "section:has(> i + b) > :not(i)",
    "section > b:nth-of-type(2)",
    ":not(:has(+ .tag))",
    ":is(.tag,:unknown-pseudo)",
    ":where(:unknown-pseudo,.hot)",
    ":nth-child(2n+1 of :not(em))",
]
actual = subprocess.check_output(
    ["target/release/matchprobe"], input="\n".join(selectors) + "\n", text=True
).splitlines()
rows = []
for width in [390, 1440]:
    expected = browser(
        html,
        "const sels="
        + json.dumps(selectors)
        + ';result.textContent=JSON.stringify(sels.map(s=>Array.from(document.querySelectorAll(s)).map(e=>e.dataset.key).filter(Boolean).join(",")))',
        width,
    )
    for s, a, b in zip(selectors, actual, expected, strict=True):
        rows.append(dict(width=width, selector=s, rust=a, chrome=b, passed=a == b))
    panels = []
    for title, key in [
        ("Chrome reference", "chrome"),
        ("Rust selectors via scraper", "rust"),
    ]:
        subset = [
            r for r in rows if r["width"] == width and r["selector"] in selectors[-5:]
        ]
        panels.append(
            (
                title,
                "".join(
                    "<div><code>"
                    + r["selector"]
                    + "</code> → "
                    + (r[key] or "∅")
                    + "</div>"
                    for r in subset
                ),
            )
        )
    picture("follow", width, panels)
save("follow", rows)
