#!/usr/bin/env python3
"""Check one scratch save recorded renderer entry and return with an instance."""

import json
import sys
from pathlib import Path


def fail(message):
    print(message, file=sys.stderr)
    raise SystemExit(1)


def main():
    document = json.loads(Path(sys.argv[1]).read_text())
    if document.get("failure"):
        fail(f"runner failure: {document['failure']}")
    samples = [sample for row in document.get("rows") or [] for sample in row.get("samples") or []]
    if len(samples) != 1:
        fail(f"expected one smoke sample, found {len(samples)}")
    records = samples[0].get("rendererInvocations")
    if not isinstance(records, list) or not records:
        fail("renderer invocations missing")
    phases = {}
    for record in records:
        if not isinstance(record, dict):
            fail("invocation is not an object")
        phase = record.get("phase")
        instance = record.get("instance")
        seq = record.get("seq")
        if phase not in {"entry", "return", "error"}:
            fail(f"bad phase {phase}")
        if not isinstance(instance, str) or instance == "":
            fail("empty mounted card instance")
        if not isinstance(record.get("componentId"), str) or record["componentId"] == "":
            fail("empty component id")
        if instance == record["componentId"]:
            fail("instance collapsed to component id")
        phases.setdefault(seq, set()).add(phase)
    if not any("return" in item or "error" in item for item in phases.values()):
        fail("no renderer return or error")
    unclosed = [seq for seq, seen in phases.items() if "entry" in seen and "return" not in seen and "error" not in seen]
    if unclosed:
        fail(f"unclosed invocations {unclosed}")
    returns = [record for record in records if record.get("phase") == "return"]
    if not returns:
        fail("no renderer return")
    mounted = samples[0].get("mountedBefore")
    changed = samples[0].get("changedCards")
    if not isinstance(mounted, list) or not mounted:
        fail("no mounted cards")
    if not isinstance(changed, list) or not changed:
        fail("full control changed no card")
    mounted_ids = set(mounted)
    changed_ids = {card.get("id") for card in changed}
    returned = {record["instance"] for record in returns}
    if not changed_ids <= returned:
        fail(f"changed card missing from renderer returns: {sorted(changed_ids - returned)}")
    if not returned <= mounted_ids:
        fail(f"renderer instance is not a mounted card: {sorted(returned - mounted_ids)}")
    print(
        json.dumps(
            {
                "smoke": "pass",
                "returns": len(returns),
                "instances": len(returned),
                "mounted": len(mounted_ids),
                "changed": sorted(changed_ids),
                "stale": sorted({record["instance"] for record in returns if record.get("stale") is True}),
            }
        )
    )


if __name__ == "__main__":
    main()
