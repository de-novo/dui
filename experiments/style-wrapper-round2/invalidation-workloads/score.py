#!/usr/bin/env python3
"""Score full/route/neutral rows. Null durations stay misses and stay out of p95."""

import json
import math
import sys
from pathlib import Path


def nearest_p95(values):
    if not values:
        return None
    ordered = sorted(values)
    index = math.ceil(0.95 * len(ordered)) - 1
    return ordered[index]


def median(values):
    if not values:
        return None
    ordered = sorted(values)
    mid = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[mid]
    return (ordered[mid - 1] + ordered[mid]) / 2


def load(path):
    return json.loads(Path(path).read_text())


def changed_ids(sample):
    return [card["id"] for card in sample.get("changedCards") or []]


def group_row(row):
    samples = row["samples"]
    timed = [sample["totalMs"] for sample in samples if sample.get("totalMs") is not None]
    warm = [sample["totalMs"] for sample in samples[1:] if sample.get("totalMs") is not None]
    return {
        "width": row["width"],
        "n": len(samples),
        "visible": sum(bool(sample["visible"]) for sample in samples),
        "within66": sum(bool(sample["within66"]) for sample in samples),
        "modelAgrees": sum(bool(sample["modelAgrees"]) for sample in samples),
        "medianMs": median(timed),
        "p95Ms": nearest_p95(timed),
        "p95ExcludesMisses": any(sample.get("totalMs") is None for sample in samples),
        "firstMs": samples[0]["totalMs"] if samples else None,
        "warmMedianMs": median(warm),
        "warmWithin66": sum(bool(sample["within66"]) for sample in samples[1:]),
        "firstIsP95": bool(samples and timed and samples[0]["totalMs"] == nearest_p95(timed)),
        "renderUnique": [sample["uniqueRenders"] for sample in samples],
        "reasons": [(sample.get("invalidation") or {}).get("reason") for sample in samples],
    }


def main():
    root = Path(sys.argv[1])
    lanes = {}
    for name in ("full", "route", "neutral"):
        path = root / name / "result.json"
        if path.is_file():
            lanes[name] = load(path)
    full = lanes.get("full")
    report = {"role": "invalidation-workloads-score", "lanes": {}, "pairs": []}
    for name, document in lanes.items():
        report["lanes"][name] = {
            "population": document.get("population"),
            "workload": document.get("workload"),
            "screen": document.get("screen"),
            "binarySha256": document.get("binarySha256"),
            "baseFileSha256": document.get("baseFileSha256"),
            "archiveShaAgrees": document.get("archiveShaAgrees"),
            "groups": [group_row(row) for row in document["rows"]],
        }
    if full:
        expected = {
            (row["width"], sample["index"]): changed_ids(sample)
            for row in full["rows"]
            for sample in row["samples"]
        }
        for name in ("route", "neutral"):
            document = lanes.get(name)
            if not document:
                continue
            for row in document["rows"]:
                full_row = next(item for item in full["rows"] if item["width"] == row["width"])
                for sample, control in zip(row["samples"], full_row["samples"]):
                    wanted = expected[(row["width"], sample["index"])]
                    got = changed_ids(sample)
                    stale = [card for card in wanted if card not in got]
                    extra = [card for card in got if card not in wanted]
                    report["pairs"].append(
                        {
                            "lane": name,
                            "width": row["width"],
                            "index": sample["index"],
                            "first": sample["index"] == 1,
                            "id": sample["id"],
                            "fullMs": control["totalMs"],
                            "laneMs": sample["totalMs"],
                            "fullWithin66": control["within66"],
                            "laneWithin66": sample["within66"],
                            "transition": (
                                "miss-to-pass"
                                if (not control["within66"] and sample["within66"])
                                else "pass-to-miss"
                                if (control["within66"] and not sample["within66"])
                                else "same"
                            ),
                            "visible": sample["visible"],
                            "modelAgrees": sample["modelAgrees"],
                            "staleCards": stale,
                            "extraCards": extra,
                            "uniqueRenders": sample["uniqueRenders"],
                            "serverScreens": (sample.get("invalidation") or {}).get("affectedScreens"),
                            "serverReason": (sample.get("invalidation") or {}).get("reason"),
                            "visibleModelAndChangedCardsAgree": bool(
                                control["visible"]
                                and control["modelAgrees"]
                                and sample["visible"]
                                and sample["modelAgrees"]
                                and not stale
                                and not extra
                            ),
                        }
                    )
    out = root / "summary.json"
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(out)


if __name__ == "__main__":
    main()
