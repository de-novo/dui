#!/usr/bin/env python3
"""Small dependency-free validator for rules/render/ios.json against the v1 render-rule shape."""
import json, sys
from pathlib import Path
ROOT=Path(__file__).resolve().parents[3]

def fail(msg):
    print(f"rules/render/ios.json: {msg}", file=sys.stderr)
    return 1

def main():
    schema=json.load(open(ROOT/"rules/render/schema.json"))
    pack=json.load(open(ROOT/"rules/render/ios.json"))
    if schema.get("properties",{}).get("schemaVersion",{}).get("const")!=1: return fail("schema.json does not require schemaVersion 1")
    if pack.get("schemaVersion")!=1: return fail("schemaVersion is not 1")
    if pack.get("platform")!="ios": return fail("platform is not ios")
    if pack.get("sourceModelSchema")!=1: return fail("sourceModelSchema is not 1")
    records=pack.get("records")
    if not isinstance(records,list) or not records: return fail("records is missing or empty")
    statuses={"supported","approximate","lossy","not-implemented","unrenderable"}
    fallback={"none","static","placeholder","unrenderable"}
    seen=set()
    for i,record in enumerate(records):
        for key in ("cell","fieldPath","status","read","draw"):
            if key not in record: return fail(f"record {i} missing {key}")
        if record["cell"] in seen: return fail(f"duplicate cell {record['cell']}")
        seen.add(record["cell"])
        if record["status"] not in statuses: return fail(f"{record['cell']} bad status")
        for key in ("read","draw"):
            if not record[key].get("code"): return fail(f"{record['cell']} missing {key}.code")
        if "loss" in record and not record["loss"].get("code"): return fail(f"{record['cell']} missing loss.code")
        if "fallback" in record and record["fallback"].get("kind") not in fallback: return fail(f"{record['cell']} bad fallback")
        evidence=record.get("evidence",{})
        if evidence.get("result") not in ("pass","fail","not-run",None): return fail(f"{record['cell']} bad evidence result")
    print(f"render-ios rules: {len(records)} records valid")
    return 0

if __name__=="__main__": sys.exit(main())
