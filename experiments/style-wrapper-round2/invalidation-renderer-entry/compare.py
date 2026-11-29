#!/usr/bin/env python3
"""Compare renderer returns with the full lane's changed card instances.

Agreement is exact set equality. There is no acceptance threshold. A failed
hypothesis still writes a completed comparison. The historical 84/160 memo
figure is recorded as an independent prior measurement and is not computed here.
"""

import json
import sys
from collections import Counter
from pathlib import Path

LANES = ("full", "route", "neutral")
SELECTIVE = ("route", "neutral")
WORKLOADS = ("dui-site", "astro-paper", "shadcn-admin", "shadcn-store")
HISTORICAL_MEMO = {
    "allowed": 84,
    "of": 160,
    "source": "experiments/style-wrapper-round2/invalidation-render-audit",
    "independent": True,
    "notThisRun": True,
}


def load_json(path: Path):
    return json.loads(path.read_text())


def invocations_of(sample):
    if not isinstance(sample, dict):
        return None
    records = sample.get("rendererInvocations")
    if not isinstance(records, list):
        return None
    cleaned = []
    for record in records:
        if not isinstance(record, dict):
            return None
        phase = record.get("phase")
        instance = record.get("instance")
        component = record.get("componentId")
        seq = record.get("seq")
        if phase not in {"entry", "return", "error"}:
            return None
        if not isinstance(instance, str) or not isinstance(component, str) or component == "":
            return None
        if isinstance(seq, bool) or not isinstance(seq, int):
            return None
        cleaned.append(
            {
                "seq": seq,
                "phase": phase,
                "instance": instance,
                "componentId": component,
                "modelStamp": record.get("modelStamp") if isinstance(record.get("modelStamp"), int) else None,
                "outputStamp": record.get("outputStamp") if isinstance(record.get("outputStamp"), str) else None,
                "stale": record.get("stale") is True,
                "error": record.get("error") if isinstance(record.get("error"), str) else None,
            }
        )
    return cleaned


def changed_ids(sample):
    if not isinstance(sample, dict):
        return None
    cards = sample.get("changedCards")
    if not isinstance(cards, list):
        return None
    ids = []
    for card in cards:
        if not isinstance(card, dict) or not isinstance(card.get("id"), str) or card.get("id") == "":
            return None
        ids.append(card["id"])
    return ids


def mounted_ids(sample):
    if not isinstance(sample, dict):
        return None
    mounted = sample.get("mountedBefore")
    if not isinstance(mounted, list) or any(not isinstance(card, str) or card == "" for card in mounted):
        return None
    return mounted


def index_samples(document):
    found = {}
    if not isinstance(document, dict):
        return found
    for row in document.get("rows") or []:
        if not isinstance(row, dict) or not isinstance(row.get("width"), int):
            continue
        for sample in row.get("samples") or []:
            if not isinstance(sample, dict) or isinstance(sample.get("index"), bool):
                continue
            if not isinstance(sample.get("index"), int):
                continue
            found[(row["width"], sample["index"])] = sample
    return found


def analyze_invocations(records):
    by_seq = {}
    for record in records:
        by_seq.setdefault(record["seq"], []).append(record["phase"])
    unclosed = sorted(seq for seq, phases in by_seq.items() if "return" not in phases and "error" not in phases)
    returns = [record for record in records if record["phase"] == "return"]
    errors = [record for record in records if record["phase"] == "error"]
    missing_instance = [
        record["seq"]
        for record in records
        if record["instance"] == "" and record["phase"] in {"entry", "return", "error"}
    ]
    counts = Counter(record["instance"] for record in returns if record["instance"])
    stale = sorted({record["instance"] for record in returns if record["stale"] and record["instance"]})
    error_instances = sorted({record["instance"] for record in errors if record["instance"]})
    components = {}
    for record in returns:
        if not record["instance"]:
            continue
        components.setdefault(record["componentId"], set()).add(record["instance"])
    shared = [
        {"componentId": component, "instances": sorted(instances)}
        for component, instances in sorted(components.items())
        if len(instances) > 1
    ]
    repeats = {instance: count for instance, count in sorted(counts.items()) if count > 1}
    return {
        "entries": sum(record["phase"] == "entry" for record in records),
        "returns": len(returns),
        "errors": len(errors),
        "unclosed": unclosed,
        "missingInstanceSeqs": sorted(set(missing_instance)),
        "returnedInstances": sorted(counts),
        "repeatCounts": repeats,
        "staleInstances": stale,
        "errorInstances": error_instances,
        "sharedComponents": shared,
    }


def comparison_row(workload, lane, width, index, full_sample, lane_sample):
    missing = []
    expected = changed_ids(full_sample) if full_sample is not None else None
    if full_sample is None:
        missing.append("full-control-absent")
        expected = None
    elif expected is None:
        missing.append("full-control-changed-cards-absent")
    lane_records = invocations_of(lane_sample) if lane_sample is not None else None
    if lane_sample is None:
        missing.append("selective-sample-absent")
    elif lane_records is None:
        missing.append("renderer-field-absent")
    full_records = invocations_of(full_sample) if full_sample is not None else None
    if full_sample is not None and full_records is None:
        missing.append("full-control-renderer-field-absent")
    facts = analyze_invocations(lane_records or [])
    full_facts = analyze_invocations(full_records or [])
    if facts["unclosed"]:
        missing.append("unclosed-invocation")
    if facts["missingInstanceSeqs"]:
        missing.append("missing-instance")
    if expected is not None and full_records is not None:
        returned = set(full_facts["returnedInstances"])
        absent = sorted(card for card in expected if card not in returned)
        if absent:
            missing.append("full-control-changed-card-not-returned")
    expected_set = list(dict.fromkeys(expected or []))
    actual_set = facts["returnedInstances"]
    extra = sorted(set(actual_set) - set(expected_set))
    lacked = sorted(set(expected_set) - set(actual_set))
    if lane_sample is not None and not isinstance(lane_sample.get("modelAgrees"), bool):
        missing.append("model-agreement-absent")
        fresh_mismatch = False
    else:
        fresh_mismatch = bool(lane_sample and lane_sample.get("modelAgrees") is False)
    agreement = not missing and not extra and not lacked
    return {
        "workload": workload,
        "lane": lane,
        "width": width,
        "index": index,
        "comparisonCompleted": True,
        "agreement": agreement,
        "freshModelMismatch": fresh_mismatch,
        "expectedChanged": expected_set,
        "returnedInstances": actual_set,
        "missingFromExpected": lacked,
        "extraInstances": extra,
        "repeatCounts": facts["repeatCounts"],
        "staleInstances": facts["staleInstances"],
        "errorInstances": facts["errorInstances"],
        "sharedComponents": facts["sharedComponents"],
        "entries": facts["entries"],
        "returns": facts["returns"],
        "errors": facts["errors"],
        "unclosedEntries": len(facts["unclosed"]),
        "mounted": mounted_ids(lane_sample) if lane_sample is not None else None,
        "modelAgrees": None if lane_sample is None else lane_sample.get("modelAgrees"),
        "missingEvidence": missing,
    }


def collect(root: Path):
    rows = []
    documents = {}
    for workload in WORKLOADS:
        documents[workload] = {}
        for lane in LANES:
            path = root / workload / "text" / lane / "result.json"
            documents[workload][lane] = load_json(path) if path.is_file() else None
        full = index_samples(documents[workload]["full"])
        selective_keys = set(full)
        for lane in SELECTIVE:
            selective_keys.update(index_samples(documents[workload][lane]))
        for width, index in sorted(selective_keys):
            for lane in SELECTIVE:
                rows.append(
                    comparison_row(
                        workload,
                        lane,
                        width,
                        index,
                        full.get((width, index)),
                        index_samples(documents[workload][lane]).get((width, index)),
                    )
                )
        if not selective_keys:
            for lane in SELECTIVE:
                rows.append(comparison_row(workload, lane, None, None, None, None))
    return rows


def summarize(rows):
    completed = [row for row in rows if row["comparisonCompleted"] is True]
    agreed = [row for row in completed if row["agreement"] is True]

    def lane_count(lane, chosen):
        return sum(row["lane"] == lane for row in chosen)

    return {
        "role": "invalidation-renderer-entry-comparison",
        "acceptanceThreshold": None,
        "historicalMemoClaims": HISTORICAL_MEMO,
        "identities": len({(row["workload"], row["width"], row["index"]) for row in rows}),
        "comparisons": len(rows),
        "comparisonCompleted": len(completed),
        "agreement": {
            "route": lane_count("route", agreed),
            "neutral": lane_count("neutral", agreed),
            "total": len(agreed),
        },
        "freshModelMismatch": sum(row["freshModelMismatch"] for row in rows),
        "rowsWithMissingEvidence": sum(bool(row["missingEvidence"]) for row in rows),
        "rowsWithRepeats": sum(bool(row["repeatCounts"]) for row in rows),
        "rowsWithSharedComponents": sum(bool(row["sharedComponents"]) for row in rows),
        "rowsWithStaleOutput": sum(bool(row["staleInstances"]) for row in rows),
        "rowsWithErrors": sum(bool(row["errorInstances"]) for row in rows),
        "rows": rows,
    }


def main():
    root = Path(sys.argv[1])
    out = Path(sys.argv[2]) if len(sys.argv) > 2 else root / "comparison.json"
    report = summarize(collect(root))
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(
        json.dumps(
            {
                "out": str(out),
                "comparisons": report["comparisons"],
                "comparisonCompleted": report["comparisonCompleted"],
                "agreement": report["agreement"],
                "rowsWithMissingEvidence": report["rowsWithMissingEvidence"],
            }
        )
    )


if __name__ == "__main__":
    main()
