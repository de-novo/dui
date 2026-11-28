"""Summarize paired Astro/Store samples. Percentages use each edit's denominator."""
import json
from math import ceil
from pathlib import Path
from statistics import median

trace = Path(__file__).parent
rows = []
for site in ("astro", "store"):
    result = json.loads((trace / "evidence" / site / "result.json").read_text())
    for row in result["rows"]:
        samples = row["samples"]
        paired = [s for s in samples if s["paired"]]
        if any(s["totalMs"] <= 0 for s in paired):
            raise ValueError("Invalid elapsed duration")
        def stats(numbers):
            if not numbers:
                return None
            return {"median": round(median(numbers), 4),
                    "p95": round(sorted(numbers)[ceil(len(numbers) * .95) - 1], 4)}
        summary = {"site": site, "width": row["width"], "attempted": len(samples),
                   "visible": sum(bool(s["visible"]) for s in samples), "paired": len(paired)}
        for name in ("totalMs", "extractMs", "encodeMs", "parseMs", "wireBytes"):
            summary[name] = stats([s[name] for s in paired])
        for name, keys in [("extractPct", ["extractMs"]), ("encodeAndParsePct", ["encodeMs", "parseMs"])]:
            summary[name] = stats([100 * sum(s[k] for k in keys) / s["totalMs"] for s in paired])
        rows.append(summary)
print(json.dumps(rows, indent=2))
