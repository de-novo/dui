import json, math
from pathlib import Path
from shape import shape

rows = []
for i, c in enumerate(json.loads(Path("cases.json").read_text())):
    ref = json.loads(Path(f"ref-{i}.txt").read_text())
    for kern in [True, False]:
        advances = [
            shape(c["text"][:j], c["size"], kern) for j in range(1, len(ref) + 1)
        ]
        for policy in ["fractional", "round-each", "round-total"]:

            def measure(glyphs):
                widths = [g[1] for g in glyphs]
                if policy == "round-each":
                    return sum(math.floor(w + 0.5) for w in widths)
                total = sum(widths)
                return math.floor(total + 0.5) if policy == "round-total" else total

            calc = list(map(measure, advances))
            rows.append(dict(**c, kern=kern, policy=policy, chrome=ref, candidate=calc))
Path("width.json").write_text(json.dumps(rows))
