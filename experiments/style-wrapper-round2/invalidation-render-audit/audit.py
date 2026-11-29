#!/usr/bin/env python3
"""Post-hoc redraw audit for the four invalidation workloads.

Pairs each edit by workload, width, edit id, and index. A frozen screen map
translates a mounted card id to a renderer root only when that card string is
an exact `id` or `route` on one pair and the archive is verified. The audit
does not invent a `route:` prefix. Two names on the same pair are aliases.
The same component on two pairs is a duplicate root only for a mounted
population that includes both pairs.

`renders` is the useMemo push in ApproximateModelFrame. This audit never
reads that list as a renderer.render call. Actual renderer claims stay
withheld while samples have no separate call list.
"""

import argparse
import json
import math
import sys
from collections import Counter
from pathlib import Path

LANES = ("full", "route", "neutral")
SELECTIVE = ("route", "neutral")
ROOT = Path(__file__).resolve().parent
ROUND = ROOT.parent
COHORTS = (
    ("dui-site", ROUND / "invalidation-paired" / "evidence" / "text"),
    ("astro-paper", ROUND / "invalidation-workloads" / "evidence" / "astro-paper" / "text"),
    ("shadcn-admin", ROUND / "invalidation-workloads" / "evidence" / "shadcn-admin" / "text"),
    ("shadcn-store", ROUND / "invalidation-workloads" / "evidence" / "shadcn-store" / "text"),
)
DEFAULT_MAPPING = ROUND / "invalidation-paired" / "evidence" / "style-cohort-warm" / "route-component-map.json"
DEFAULT_MANIFEST = ROUND / "invalidation-inputs" / "manifest.json"
EXPECTED_IDENTITIES = 80
PROVENANCE_MANIFEST = "manifest-file-sha-no-strip"
PROVENANCE_RESULT = "result-archiveShaAgrees"

REASON_PRIORITY = (
    "duplicate-identity",
    "unpaired",
    "workload-identity",
    "base-model",
    "map-base-mismatch",
    "bad-identity",
    "unverified-archive",
    "archive-bytes",
    "invalid-mapping",
    "ambiguous-mapping",
    "missing-mapping",
    "duplicate-root",
    "duplicate-changed-card",
    "changed-card-not-mounted",
    "bad-memo-record",
    "model-disagreement",
    "duplicate-memo-evaluations",
    "missing-memo-evaluations",
    "extra-memo-evaluations",
    "unproven-full-control",
)
ACTUAL_REASON = "no-actual-call-instrumentation"
INSTRUMENTATION = {
    "memoField": "renders",
    "actualRendererField": None,
    "actualCallInstrumentation": False,
    "memoEvaluationsRecorded": True,
    "recorder": "ApproximateModelFrame pushes componentId inside useMemo before renderer.render",
    "source": "experiments/style-wrapper-round2/invalidation-paired/overlay.py",
}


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


def load_json(path):
    return json.loads(Path(path).read_text())


def sort_reasons(reasons):
    rank = {reason: index for index, reason in enumerate(REASON_PRIORITY)}
    return sorted(set(reasons), key=lambda reason: (rank.get(reason, len(rank)), reason))


def call_list(sample):
    renders = sample.get("renders") if isinstance(sample, dict) else None
    if not isinstance(renders, list) or any(not isinstance(call, str) or call == "" for call in renders):
        return None
    return renders


def repeated_ids(calls):
    counts = Counter(calls)
    return sorted(call for call, count in counts.items() if count > 1)


def compare_calls(actual, expected):
    actual_counts = Counter(actual)
    wanted = Counter(expected)
    return {
        "missing": sorted(call for call, count in wanted.items() if actual_counts[call] < count),
        "extra": sorted(call for call, count in actual_counts.items() if count > wanted[call]),
        "repeated": repeated_ids(actual),
    }


def changed_ids(sample):
    cards = sample.get("changedCards") if isinstance(sample, dict) else None
    if not isinstance(cards, list):
        return None
    ids = []
    for card in cards:
        if not isinstance(card, dict) or not isinstance(card.get("id"), str) or card.get("id") == "":
            return None
        ids.append(card["id"])
    return ids


def mounted_ids(sample):
    mounted = sample.get("mountedBefore") if isinstance(sample, dict) else None
    if not isinstance(mounted, list) or any(not isinstance(card, str) or card == "" for card in mounted):
        return None
    return mounted


def measured_ms(sample):
    if not isinstance(sample, dict) or sample.get("visible") is not True:
        return None
    total = sample.get("totalMs")
    if isinstance(total, bool) or not isinstance(total, (int, float)):
        return None
    return total


def verified_archive(document):
    sha = document.get("archiveSha256")
    base = document.get("baseFileSha256")
    if document.get("archiveShaAgrees") is not True:
        return None
    if not isinstance(sha, str) or sha == "" or sha != base:
        return None
    size = document.get("baseModelBytes")
    if size is not None and type(size) is not int:
        return None
    return {"sha256": sha, "bytes": size, "provenance": PROVENANCE_RESULT}


def archive_flag_absent(document):
    return "archiveShaAgrees" not in document or document.get("archiveShaAgrees") is None


def parse_screens(screens):
    """Index each pair's exact id and route. Do not prefix one to invent the other.

    The same pair's two strings are aliases of one component. An identifier
    claimed by two pairs is a cross-row collision. A component shared by two
    pairs is recorded and judged later, against one mounted population.
    """
    if not isinstance(screens, list):
        return {"status": "ambiguous-mapping"}
    routes = {}
    row_of = {}
    for index, screen in enumerate(screens):
        if not isinstance(screen, dict):
            return {"status": "ambiguous-mapping"}
        if any(key in screen for key in ("card", "renderer", "cards", "renderers")):
            return {"status": "ambiguous-mapping"}
        route = screen.get("route")
        component = screen.get("component")
        if not isinstance(route, str) or route == "" or not isinstance(component, str) or component == "":
            return {"status": "ambiguous-mapping"}
        identifiers = []
        if "id" in screen:
            ident = screen.get("id")
            if not isinstance(ident, str) or ident == "":
                return {"status": "ambiguous-mapping"}
            identifiers.append(ident)
        if route not in identifiers:
            identifiers.append(route)
        for ident in identifiers:
            owner = row_of.get(ident)
            if owner is not None and owner != index:
                return {"status": "ambiguous-mapping"}
            routes[ident] = component
            row_of[ident] = index
    return {"status": "ok", "routes": routes, "rowOf": row_of, "rowCount": len(screens)}


def parse_archive_entry(entry):
    if not isinstance(entry, dict):
        return {"status": "invalid-mapping"}
    sha = entry.get("archiveSha256") if isinstance(entry.get("archiveSha256"), str) else None
    if any(key in entry for key in ("cards", "renderers", "card", "renderer")):
        return {"status": "ambiguous-mapping", "sha256": sha}
    sha = entry.get("archiveSha256")
    if not isinstance(sha, str) or sha == "":
        return {"status": "invalid-mapping"}
    size = entry.get("bytes")
    if size is not None and type(size) is not int:
        return {"status": "invalid-mapping", "sha256": sha}
    if "screens" in entry and "pairs" in entry:
        return {"status": "ambiguous-mapping", "sha256": sha}
    if "screens" in entry:
        rows = entry.get("screens")
    elif "pairs" in entry:
        rows = entry.get("pairs")
    else:
        return {"status": "invalid-mapping", "sha256": sha}
    parsed = parse_screens(rows)
    parsed["sha256"] = sha
    parsed["bytes"] = size
    for key in (
        "archiveAgrees",
        "canonicalAgrees",
        "strippedCanonicalAgrees",
        "canonicalHash",
        "strippedCanonicalHash",
        "fileSha256",
        "identicalCopies",
        "hashKind",
    ):
        if key in entry:
            parsed[key] = entry[key]
    return parsed


def display_path(path):
    path = Path(path)
    try:
        return str(path.resolve().relative_to(ROUND))
    except ValueError:
        return str(path)


def load_mapping(path):
    path = Path(path)
    report = {"path": display_path(path), "present": path.exists(), "status": "absent", "archives": []}
    if not path.exists():
        report["bySha"] = {}
        return report
    if path.is_dir():
        report["status"] = "not-a-file"
        report["bySha"] = {}
        return report
    try:
        document = load_json(path)
    except (OSError, json.JSONDecodeError):
        report["status"] = "unreadable"
        report["bySha"] = {}
        return report
    role = document.get("role") if isinstance(document, dict) else None
    entries = None
    if role == "archive-screen-map":
        entries = document.get("maps")
    elif role == "frozen-route-component-map":
        entries = document.get("workloads")
    if (
        not isinstance(document, dict)
        or entries is None
        or not isinstance(entries, list)
        or any(key in document for key in ("cards", "renderers"))
    ):
        report["status"] = "invalid-document"
        report["bySha"] = {}
        return report
    by_sha = {}
    archives = []
    for entry in entries:
        parsed = parse_archive_entry(entry)
        sha = parsed.get("sha256")
        if not isinstance(sha, str):
            archives.append({"archiveSha256": None, "status": parsed["status"], "routes": 0})
            continue
        if sha in by_sha:
            parsed = {"status": "ambiguous-mapping", "sha256": sha, "bytes": parsed.get("bytes")}
        by_sha[sha] = parsed
        archives.append(
            {
                "archiveSha256": sha,
                "status": parsed["status"],
                "routes": parsed.get("rowCount") if isinstance(parsed.get("rowCount"), int) else 0,
                "bytes": parsed.get("bytes"),
            }
        )
    report["status"] = "loaded"
    report["bySha"] = by_sha
    report["archives"] = archives
    return report


def index_lane(document):
    found = {}
    duplicates = set()
    for row in document.get("rows") or []:
        if not isinstance(row, dict):
            continue
        width = row.get("width")
        for sample in row.get("samples") or []:
            if not isinstance(sample, dict):
                continue
            key = (width, sample.get("id"), sample.get("index"))
            if key in found:
                duplicates.add(key)
            found[key] = sample
    return found, duplicates


def cohort_problems(name, lanes):
    problems = []
    bases = []
    screens = []
    for document in lanes.values():
        workload = document.get("workload")
        if name == "dui-site":
            if workload not in (None, "", "dui-site"):
                problems.append("workload-identity")
        elif workload != name:
            problems.append("workload-identity")
        bases.append(document.get("baseModelHash"))
        screens.append(document.get("screen"))
    if len(bases) != len(lanes) or any(not isinstance(base, str) or base == "" for base in bases) or len(set(bases)) != 1:
        problems.append("base-model")
    if len(screens) != len(lanes) or len(set(screens)) != 1:
        problems.append("workload-identity")
    return sort_reasons(problems)


def cohort_archive(lanes):
    verified = []
    for document in lanes.values():
        item = verified_archive(document)
        if item is None:
            return None
        item["baseModelHash"] = document.get("baseModelHash")
        verified.append(item)
    sha = verified[0]["sha256"]
    size = verified[0]["bytes"]
    base = verified[0]["baseModelHash"]
    if any(item["sha256"] != sha or item["bytes"] != size or item["baseModelHash"] != base for item in verified):
        return None
    return verified[0]


def load_manifest_pins(path):
    path = Path(path)
    report = {"path": display_path(path), "present": path.is_file(), "status": "absent", "pins": {}}
    if not path.is_file():
        return report
    try:
        document = load_json(path)
    except (OSError, json.JSONDecodeError):
        report["status"] = "unreadable"
        return report
    projects = document.get("projects") if isinstance(document, dict) else None
    if not isinstance(projects, list):
        report["status"] = "invalid"
        return report
    pins = {}
    conflict = False
    for project in projects:
        if not isinstance(project, dict):
            continue
        sha = project.get("archiveSha256")
        size = project.get("archiveBytes")
        if not isinstance(sha, str) or sha == "" or type(size) is not int:
            continue
        if sha in pins and pins[sha] != size:
            conflict = True
            pins[sha] = None
            continue
        pins.setdefault(sha, size)
    report["status"] = "conflict" if conflict else "loaded"
    report["pins"] = pins
    return report


def provenance_archive(lanes, mapping, pins):
    """Join a map entry by file SHA, identical copies, bytes, and no-strip hash.

    The result documents have no archiveShaAgrees. The workload name is not a key.
    Every one of the three documents must carry the same baseModelHash and byte size.
    """
    if mapping.get("status") != "loaded" or pins.get("status") != "loaded":
        return None
    documents = [lanes[lane] for lane in LANES if lane in lanes]
    if len(documents) != len(LANES) or any(not archive_flag_absent(document) for document in documents):
        return None
    hashes = [document.get("baseModelHash") for document in documents]
    sizes = [document.get("baseModelBytes") for document in documents]
    if any(not isinstance(base, str) or base == "" for base in hashes) or len(set(hashes)) != 1:
        return None
    if any(type(size) is not int for size in sizes) or len(set(sizes)) != 1:
        return None
    base = hashes[0]
    size = sizes[0]
    matches = []
    for sha, entry in mapping.get("bySha", {}).items():
        file_sha = entry.get("fileSha256")
        if entry.get("status") != "ok":
            continue
        if not isinstance(file_sha, str) or file_sha == "" or file_sha != sha:
            continue
        if entry.get("identicalCopies") is not True:
            continue
        if entry.get("hashKind") != "paired-canonical-no-strip":
            continue
        if entry.get("canonicalAgrees") is not True or entry.get("canonicalHash") != base:
            continue
        if entry.get("archiveAgrees") is False:
            continue
        if entry.get("bytes") != size or pins["pins"].get(file_sha) != size:
            continue
        matches.append(entry)
    if len(matches) != 1:
        return None
    return {
        "sha256": matches[0]["sha256"],
        "bytes": size,
        "baseModelHash": base,
        "provenance": PROVENANCE_MANIFEST,
    }


HARD_MAP_BLOCKS = {
    "unverified-archive",
    "archive-bytes",
    "map-base-mismatch",
    "ambiguous-mapping",
    "invalid-mapping",
    "missing-mapping",
}


def lookup_map(mapping, archive):
    """Join a map entry by verified archive SHA. Workload ids are not a key."""
    empty = {"rowOf": None}
    if mapping["status"] == "absent":
        return {"status": "missing-mapping", "routes": None, "blockers": ["missing-mapping"], **empty}
    if mapping["status"] != "loaded":
        return {"status": "invalid-mapping", "routes": None, "blockers": ["invalid-mapping"], **empty}
    if archive is None:
        return {"status": "unverified-archive", "routes": None, "blockers": ["unverified-archive"], **empty}
    entry = mapping["bySha"].get(archive["sha256"])
    if entry is None:
        return {"status": "missing-mapping", "routes": None, "blockers": ["missing-mapping"], **empty}
    blockers = []
    status = entry.get("status")
    if status != "ok":
        blockers.append(status or "invalid-mapping")
    if archive["bytes"] is not None and entry.get("bytes") is not None and entry["bytes"] != archive["bytes"]:
        blockers.append("archive-bytes")
    provenance = archive.get("provenance")
    if provenance == PROVENANCE_MANIFEST:
        if entry.get("archiveAgrees") is False:
            blockers.append("unverified-archive")
        if entry.get("strippedCanonicalAgrees") is False:
            blockers.append("map-base-mismatch")
    else:
        if "archiveAgrees" in entry and entry.get("archiveAgrees") is not True:
            blockers.append("unverified-archive")
        stripped = entry.get("strippedCanonicalHash")
        if entry.get("strippedCanonicalAgrees") is False or (isinstance(stripped, str) and stripped != archive.get("baseModelHash")):
            blockers.append("map-base-mismatch")
    blockers = sort_reasons(blockers)
    opened = not any(reason in HARD_MAP_BLOCKS for reason in blockers)
    return {
        "status": "ok" if not blockers else "blocked",
        "routes": entry.get("routes") if opened else None,
        "rowOf": entry.get("rowOf") if opened else None,
        "blockers": blockers,
    }


def population_duplicate(mounted, routes, row_of):
    """Two mounted cards share a component only when they come from different pairs."""
    rows_for_component = {}
    for card in mounted:
        rows_for_component.setdefault(routes[card], set()).add(row_of[card])
    return any(len(rows) > 1 for rows in rows_for_component.values())


def components_for(cards, routes, row_of):
    """One component per pair. A second alias of a pair already seen is not a second root."""
    seen = set()
    components = []
    for card in cards:
        row = row_of[card]
        if row in seen:
            continue
        seen.add(row)
        components.append(routes[card])
    return components


def memo_view(calls, faults):
    if calls is None:
        return {"evaluations": None, "unique": None, "repeated": None, "missing": None, "extra": None}
    repeated = faults["repeated"] if faults is not None else repeated_ids(calls)
    return {
        "evaluations": len(calls),
        "unique": len(set(calls)),
        "repeated": repeated,
        "missing": None if faults is None else faults["missing"],
        "extra": None if faults is None else faults["extra"],
    }


def full_control(full, archive, entry):
    """Prove the full lane evaluated every mounted root once. Failure is unproven."""
    reasons = []
    if archive is None:
        reasons.append("unverified-archive")
    else:
        reasons.extend(entry.get("blockers") or [])
        if entry.get("status") not in ("ok", "blocked", "duplicate-root") and not entry.get("blockers"):
            reasons.append(entry.get("status") or "missing-mapping")
    mounted = mounted_ids(full)
    changed = changed_ids(full)
    calls = call_list(full)
    if not isinstance(full, dict) or full.get("modelAgrees") is not True:
        reasons.append("model-disagreement")
    if mounted is None or changed is None or calls is None:
        reasons.append("bad-memo-record")
        reasons.append("unproven-full-control")
        return sort_reasons(reasons), None, None
    if len(mounted) != len(set(mounted)):
        reasons.append("duplicate-root")
    if len(changed) != len(set(changed)):
        reasons.append("duplicate-changed-card")
    if any(card not in mounted for card in changed):
        reasons.append("changed-card-not-mounted")
    routes = entry.get("routes")
    row_of = entry.get("rowOf") or {}
    expected_changed = None
    faults = None
    if routes is not None and not any(reason in HARD_MAP_BLOCKS for reason in reasons):
        unresolved = any(card not in routes or card not in row_of for card in mounted)
        if unresolved:
            reasons.append("missing-mapping")
        elif "duplicate-root" in reasons or population_duplicate(mounted, routes, row_of):
            if "duplicate-root" not in reasons:
                reasons.append("duplicate-root")
        else:
            faults = compare_calls(calls, components_for(mounted, routes, row_of))
            if faults["repeated"]:
                reasons.append("duplicate-memo-evaluations")
            if faults["missing"]:
                reasons.append("missing-memo-evaluations")
            if faults["extra"]:
                reasons.append("extra-memo-evaluations")
            if "duplicate-changed-card" not in reasons and "changed-card-not-mounted" not in reasons:
                if any(card not in routes or card not in row_of for card in changed):
                    reasons.append("missing-mapping")
                else:
                    expected_changed = components_for(changed, routes, row_of)
    if repeated_ids(calls) and "duplicate-memo-evaluations" not in reasons:
        reasons.append("duplicate-memo-evaluations")
    if reasons:
        reasons.append("unproven-full-control")
    return sort_reasons(reasons), expected_changed, faults


def selective_reasons(sample, expected, full_reasons, missing):
    reasons = list(full_reasons)
    if missing:
        reasons.append("unpaired")
        return sort_reasons(reasons), None
    if sample is None:
        return sort_reasons(reasons), None
    if sample.get("modelAgrees") is not True:
        reasons.append("model-disagreement")
    calls = call_list(sample)
    if calls is None:
        reasons.append("bad-memo-record")
        return sort_reasons(reasons), None
    faults = None
    if expected is None:
        if repeated_ids(calls):
            reasons.append("duplicate-memo-evaluations")
    else:
        faults = compare_calls(calls, expected)
        if faults["repeated"]:
            reasons.append("duplicate-memo-evaluations")
        if faults["missing"]:
            reasons.append("missing-memo-evaluations")
        if faults["extra"]:
            reasons.append("extra-memo-evaluations")
    return sort_reasons(reasons), faults


def valid_key(key):
    width, sample_id, index = key
    return isinstance(width, int) and not isinstance(width, bool) and isinstance(sample_id, str) and sample_id != "" and type(index) is int


def clock_bucket():
    return {"cold": [], "warm": [], "coldWithin66": 0, "warmWithin66": 0, "coldMisses": 0, "warmMisses": 0, "coldN": 0, "warmN": 0}


def add_clock(bucket, sample, cold):
    side = "cold" if cold else "warm"
    bucket[side + "N"] += 1
    total = measured_ms(sample)
    if total is None:
        bucket[side + "Misses"] += 1
        return
    bucket[side].append(total)
    if sample.get("within66") is True:
        bucket[side + "Within66"] += 1


def merge_clock(into, other):
    into["cold"].extend(other["cold"])
    into["warm"].extend(other["warm"])
    for key in ("coldWithin66", "warmWithin66", "coldMisses", "warmMisses", "coldN", "warmN"):
        into[key] += other[key]


def finish_clock(bucket):
    cold = bucket["cold"]
    warm = bucket["warm"]
    return {
        "coldN": bucket["coldN"],
        "coldMeasured": len(cold),
        "coldMisses": bucket["coldMisses"],
        "coldMs": cold[0] if len(cold) == 1 else None,
        "coldMedianMs": median(cold),
        "coldWithin66": bucket["coldWithin66"],
        "warmN": bucket["warmN"],
        "warmMeasured": len(warm),
        "warmMisses": bucket["warmMisses"],
        "warmMedianMs": median(warm),
        "warmP95Ms": nearest_p95(warm),
        "warmWithin66": bucket["warmWithin66"],
        "allWithin66": bucket["coldWithin66"] + bucket["warmWithin66"],
        "allN": bucket["coldN"] + bucket["warmN"],
    }


def pattern_counts(samples):
    counts = Counter()
    for sample in samples:
        calls = call_list(sample)
        mounted = mounted_ids(sample)
        if calls is None or mounted is None:
            counts["unreadable"] += 1
            continue
        counts[(len(calls), len(set(calls)), len(mounted))] += 1
    patterns = []
    for key, count in sorted(counts.items(), key=lambda item: (str(item[0]), item[1])):
        if key == "unreadable":
            patterns.append({"unreadable": count})
            continue
        evaluations, unique, mounted = key
        patterns.append({"evaluations": evaluations, "unique": unique, "mounted": mounted, "samples": count})
    return patterns


def audit(cohorts, mapping_path, manifest_path=None):
    mapping = load_mapping(mapping_path)
    manifest = load_manifest_pins(DEFAULT_MANIFEST if manifest_path is None else manifest_path)
    workload_order = [name for name, _root in cohorts]
    pairs = []
    raw_clocks = {}
    workload_counts = {}
    for name, root in cohorts:
        root = Path(root)
        lanes = {}
        missing_lanes = []
        for lane in LANES:
            path = root / lane / "result.json"
            if not path.is_file():
                missing_lanes.append(lane)
                continue
            lanes[lane] = load_json(path)
        problems = cohort_problems(name, lanes)
        if missing_lanes or len(lanes) != len(LANES):
            problems = sort_reasons([*problems, "unpaired"])
        archive = None
        if len(lanes) == len(LANES) and "base-model" not in problems and "workload-identity" not in problems:
            archive = cohort_archive(lanes)
            if archive is None:
                archive = provenance_archive(lanes, mapping, manifest)
            if archive is None:
                problems = sort_reasons([*problems, "unverified-archive"])
        entry = lookup_map(mapping, archive)
        indexed = {}
        duplicates = {}
        for lane, document in lanes.items():
            found, dupes = index_lane(document)
            indexed[lane] = found
            duplicates[lane] = dupes
        keys = set()
        for lane in indexed:
            keys.update(indexed[lane])
        workload_clocks = {lane: {} for lane in LANES}
        full_samples = []
        for key in keys:
            width = key[0]
            present = {lane: indexed.get(lane, {}).get(key) for lane in LANES}
            duplicated = any(key in duplicates.get(lane, ()) for lane in LANES)
            identity_reasons = list(problems)
            if not valid_key(key):
                identity_reasons.append("bad-identity")
            if duplicated:
                identity_reasons.append("duplicate-identity")
            full = present.get("full")
            if full is None:
                identity_reasons.append("unpaired")
            full_reasons, expected, full_faults = ([], None, None)
            if full is not None and not duplicated and "bad-identity" not in identity_reasons and "workload-identity" not in identity_reasons and "base-model" not in identity_reasons:
                full_reasons, expected, full_faults = full_control(full, archive, entry)
            else:
                full_reasons = sort_reasons([*identity_reasons, "unproven-full-control"])
                if archive is None and "unverified-archive" not in full_reasons:
                    full_reasons = sort_reasons([*full_reasons, "unverified-archive"])
            if full is not None:
                full_samples.append(full)
            for lane in LANES:
                sample = present.get(lane)
                if sample is None or duplicated or "bad-identity" in identity_reasons:
                    continue
                bucket = workload_clocks[lane].setdefault(width, clock_bucket())
                add_clock(bucket, sample, key[2] == 1)
            for lane in SELECTIVE:
                sample = present.get(lane)
                withheld = duplicated or "bad-identity" in identity_reasons
                reasons, lane_faults = selective_reasons(
                    None if withheld else sample,
                    None if withheld or identity_reasons else expected,
                    sort_reasons([*identity_reasons, *full_reasons]),
                    sample is None,
                )
                memo_allowed = not reasons
                pairs.append(
                    {
                        "workload": name,
                        "width": width,
                        "id": key[1],
                        "index": key[2],
                        "cold": key[2] == 1,
                        "lane": lane,
                        "reasons": reasons,
                        "primaryReason": reasons[0] if reasons else None,
                        "memoClaimAllowed": memo_allowed,
                        "actualRendererClaimAllowed": False,
                        "actualReason": ACTUAL_REASON,
                        "archiveSha256": None if archive is None else archive["sha256"],
                        "archiveVerified": archive is not None,
                        "archiveProvenance": None if archive is None else archive.get("provenance"),
                        "changedCards": None if full is None else changed_ids(full),
                        "expectedRoots": expected,
                        "fullModelAgrees": bool(isinstance(full, dict) and full.get("modelAgrees") is True),
                        "laneModelAgrees": bool(isinstance(sample, dict) and sample.get("modelAgrees") is True),
                        "memo": {
                            "claimAllowed": memo_allowed,
                            "full": memo_view(call_list(full) if isinstance(full, dict) else None, full_faults),
                            "lane": memo_view(call_list(sample) if isinstance(sample, dict) and not duplicated else None, lane_faults),
                        },
                        "actual": {"claimAllowed": False, "reason": ACTUAL_REASON, "calls": None},
                    }
                )
        raw_clocks[name] = workload_clocks
        reason_counts = Counter()
        primary_counts = Counter()
        memo_allowed = 0
        for pair in pairs:
            if pair["workload"] != name:
                continue
            if pair["memoClaimAllowed"]:
                memo_allowed += 1
            for reason in pair["reasons"]:
                reason_counts[reason] += 1
            if pair["primaryReason"]:
                primary_counts[pair["primaryReason"]] += 1
        workload_counts[name] = {
            "identities": len(keys),
            "selectiveComparisons": sum(1 for pair in pairs if pair["workload"] == name),
            "memoClaimAllowed": memo_allowed,
            "actualRendererClaimAllowed": 0,
            "archiveSha256": None if archive is None else archive["sha256"],
            "archiveVerified": archive is not None,
            "archiveProvenance": None if archive is None else archive.get("provenance"),
            "reasonCounts": dict(sorted(reason_counts.items())),
            "primaryReasonCounts": dict(sorted(primary_counts.items())),
            "fullMemoPatterns": pattern_counts(full_samples),
            "evidence": str(root),
        }

    def pair_sort(pair):
        width = pair["width"] if isinstance(pair["width"], int) else -1
        index = pair["index"] if type(pair["index"]) is int else -1
        return (workload_order.index(pair["workload"]) if pair["workload"] in workload_order else len(workload_order), width, str(pair["id"]), index, pair["lane"])

    pairs.sort(key=pair_sort)
    reason_counts = Counter()
    primary_counts = Counter()
    for pair in pairs:
        for reason in pair["reasons"]:
            reason_counts[reason] += 1
        if pair["primaryReason"]:
            primary_counts[pair["primaryReason"]] += 1
    clocks = {}
    lane_raw = {lane: clock_bucket() for lane in LANES}
    for name, _root in cohorts:
        clocks[name] = {}
        for lane, widths in raw_clocks.get(name, {}).items():
            clocks[name][lane] = {}
            for width, bucket in widths.items():
                clocks[name][lane][str(width)] = finish_clock(bucket)
                merge_clock(lane_raw[lane], bucket)
    lane_clocks = {lane: finish_clock(bucket) for lane, bucket in lane_raw.items()}
    complete = sum(1 for pair in pairs if pair["lane"] == "route" and "unpaired" not in pair["reasons"] and "duplicate-identity" not in pair["reasons"])
    memo_allowed = sum(1 for pair in pairs if pair["memoClaimAllowed"])
    if memo_allowed == 0:
        checklist_reason = "actual renderer calls were not instrumented, and no memo comparison passed"
    elif complete == EXPECTED_IDENTITIES and memo_allowed == len(pairs):
        checklist_reason = "memo evaluations matched the frozen map, but actual renderer calls were not instrumented"
    else:
        checklist_reason = "actual renderer calls were not instrumented, and only some memo comparisons passed"
    public_mapping = {key: value for key, value in mapping.items() if key != "bySha"}
    return {
        "role": "invalidation-render-audit",
        "expectedIdentities": EXPECTED_IDENTITIES,
        "completeIdentities": complete,
        "selectiveComparisons": len(pairs),
        "instrumentation": INSTRUMENTATION,
        "checklist": {
            "item": "independent redraw validation",
            "closed": False,
            "reason": checklist_reason,
        },
        "claims": {
            "memoEvaluation": {
                "allowed": memo_allowed,
                "withheld": len(pairs) - memo_allowed,
                "reasonCounts": dict(sorted(reason_counts.items())),
                "primaryReasonCounts": dict(sorted(primary_counts.items())),
            },
            "actualRenderer": {
                "allowed": 0,
                "withheld": len(pairs),
                "reason": ACTUAL_REASON,
            },
        },
        "counts": {
            "workloads": workload_counts,
            "memoClaimAllowed": memo_allowed,
            "actualRendererClaimAllowed": 0,
            "reasonCounts": dict(sorted(reason_counts.items())),
            "primaryReasonCounts": dict(sorted(primary_counts.items())),
        },
        "clocks": {
            "note": "Timings from the committed samples. Cold is index 1. Warm median and nearest-rank p95 omit index 1 and null durations. These figures are not a redraw result and not a neutral-fact speed claim.",
            "thresholdMs": 66,
            "warmExcludesFirst": True,
            "byLane": lane_clocks,
            "byWorkload": clocks,
        },
        "mapping": public_mapping,
        "archivePin": {"manifest": manifest["path"], "status": manifest["status"]},
        "pairs": pairs,
    }


def main():
    parser = argparse.ArgumentParser(description="Audit mounted-card redraws against a frozen screen map.")
    parser.add_argument("--mapping", default=str(DEFAULT_MAPPING), help="archive-screen-map JSON file")
    parser.add_argument("--manifest", default=str(DEFAULT_MANIFEST), help="independent archive pin manifest")
    parser.add_argument("--out", default=str(ROOT / "evidence" / "report.json"))
    args = parser.parse_args()
    report = audit(COHORTS, args.mapping, args.manifest)
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    claims = report["claims"]
    print(
        json.dumps(
            {
                "out": str(out),
                "completeIdentities": report["completeIdentities"],
                "selectiveComparisons": report["selectiveComparisons"],
                "memoClaimAllowed": claims["memoEvaluation"]["allowed"],
                "actualRendererClaimAllowed": claims["actualRenderer"]["allowed"],
                "mapping": report["mapping"]["status"],
                "primaryReasonCounts": claims["memoEvaluation"]["primaryReasonCounts"],
                "clocks": {lane: {key: bucket[key] for key in ("allN", "allWithin66", "coldN", "warmN")} for lane, bucket in report["clocks"]["byLane"].items()},
            },
            indent=2,
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
