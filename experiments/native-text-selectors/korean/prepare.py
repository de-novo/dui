import hashlib, json
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

assert (
    hashlib.sha256(Path("kr.ttf").read_bytes()).hexdigest()
    == "194018e6b2b293a7964f037b25c0249ce1418bc9ab3c971060a03aa57861e252"
)
f = TTFont("kr.ttf", recalcTimestamp=False)
instantiateVariableFont(f, {"wght": 400}, inplace=True).save("Korean.ttf")
texts = [
    "한글 글꼴과 화면",
    "서울 2026 Seoul",
    "한" * 8,
    "공" * 8,
    "A" * 8,
    "0" * 8,
    " " * 8,
    "가나다라마바사아",
]
cases = [
    dict(width=w, size=s, text=t, family="Korean", dir="ltr")
    for w in [390, 1440]
    for s in [17, 24]
    for t in texts
]
Path("cases.json").write_text(json.dumps(cases))
