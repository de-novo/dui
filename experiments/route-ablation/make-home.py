from pathlib import Path

here = Path(__file__).resolve().parent
s = (here.parent / "live-app-parity/web.mjs").read_text()
a = s.index("const routes=")
b = s.index("\n", a)
s = s[:a] + "const routes={dui:'https://dui.sh/'};" + s[b:]
s = s.replace(
    "  results.push({name,width,...identity",
    (here / "home-fragment.js").read_text()
    + "\n  results.push({name,width,...identity",
)
Path("home.mjs").write_text(s)
