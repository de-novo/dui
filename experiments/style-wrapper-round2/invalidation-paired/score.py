#!/usr/bin/env python3
"""Score full/route/neutral runs.

Null durations stay misses and stay out of the warm p95. The first sample is
reported on its own and is not part of the warm median or p95. Incomplete
samples are rejected from both.

A speed claim needs the selective lane's actual renderer calls, once each, for
the mounted cards the full control's before/after changed. Renderer ids come
from cardRenderers recorded on both samples. Each pair is one frozen screen's
route and component. The lane's own affected-component list is not that
evidence. The claim is withheld when those pairs are missing, disagree, or do
not name a mounted card. The full control must agree with a fresh model, share
the source workload and base model, and render each mounted card once.
"""

import json
import math
import sys
from collections import Counter
from pathlib import Path

LANES = ("full", "route", "neutral")
TIME_CLASSES = ("measured", "miss", "unmeasured")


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
    ids = []
    for card in sample.get("changedCards") or []:
        if isinstance(card, dict):
            ids.append(card.get("id"))
    return ids


def is_unrelated(sample):
    return sample.get("id") == "unrelated" or sample.get("expect") == "mounted-home-unchanged"


def observation_of(sample):
    recorded = sample.get("observation")
    if isinstance(recorded, dict) and "targetChanged" in recorded and "homeStable" in recorded:
        return {
            "targetChanged": bool(recorded.get("targetChanged")),
            "homeStable": bool(recorded.get("homeStable")),
            "source": "recorded",
        }
    if not is_unrelated(sample):
        return None
    changed = {card_id for card_id in changed_ids(sample) if card_id}
    mounted = [card_id for card_id in (sample.get("mountedBefore") or []) if isinstance(card_id, str)]
    homes = [card_id for card_id in mounted if card_id in ("/", "route:/")]
    targets = [card_id for card_id in changed if "examples" in card_id]
    return {
        "targetChanged": bool(targets),
        "homeStable": bool(homes) and all(card_id not in changed for card_id in homes),
        "source": "changed-cards",
    }


COLOR_PROBE_IDS = {"local-style", "inherited-style", "shared-file"}


def time_class(sample):
    explicit = sample.get("timeClass")
    if explicit in TIME_CLASSES:
        if explicit == "measured" and not (
            sample.get("visible") is True and isinstance(sample.get("totalMs"), (int, float)) and not isinstance(sample.get("totalMs"), bool)
        ):
            return "incomplete"
        return explicit
    if is_unrelated(sample):
        # The stored clock did not observe a changed target and a stable home.
        return "unmeasured"
    if (
        sample.get("id") in COLOR_PROBE_IDS
        and sample.get("visible") is False
        and sample.get("totalMs") is None
    ):
        # The stored runner compared an un-normalized color string, so a null
        # clock here is not a measured miss.
        return "unmeasured"
    if sample.get("visible") is True and isinstance(sample.get("totalMs"), (int, float)) and not isinstance(sample.get("totalMs"), bool):
        return "measured"
    if sample.get("visible") is False and sample.get("totalMs") is None:
        return "miss"
    return "incomplete"


def incomplete_reason(sample):
    if not isinstance(sample, dict):
        return "not-object"
    for key in ("id", "index", "visible", "renders", "changedCards", "modelAgrees", "within66"):
        if key not in sample:
            return f"missing-{key}"
    if not isinstance(sample.get("id"), str) or sample.get("id") == "":
        return "bad-id"
    if type(sample.get("index")) is not int:
        return "bad-index"
    if not isinstance(sample.get("visible"), bool):
        return "bad-visible"
    if not isinstance(sample.get("renders"), list):
        return "bad-renders"
    if not isinstance(sample.get("changedCards"), list):
        return "bad-changed-cards"
    if not isinstance(sample.get("modelAgrees"), bool):
        return "bad-model"
    if not isinstance(sample.get("within66"), bool):
        return "bad-within66"
    if any(not isinstance(card, dict) or not isinstance(card.get("id"), str) or card.get("id") == "" for card in sample["changedCards"]):
        return "bad-changed-id"
    if any(not isinstance(call, str) or call == "" for call in sample["renders"]):
        return "bad-render-call"
    total = sample.get("totalMs")
    if total is not None and not isinstance(total, (int, float)):
        return "bad-total"
    if isinstance(total, bool):
        return "bad-total"
    if sample["visible"] is True and total is None:
        return "visible-without-time"
    if sample["visible"] is False and total is not None:
        return "time-without-visible"
    if time_class(sample) == "incomplete":
        return "time-class"
    return None


def render_faults(sample):
    renders = sample.get("renders")
    expected = (sample.get("invalidation") or {}).get("affectedComponents") if isinstance(sample.get("invalidation"), dict) else None
    if not isinstance(renders, list) or not isinstance(expected, list):
        return None
    if any(not isinstance(call, str) for call in renders) or any(not isinstance(call, str) for call in expected):
        return None
    actual = Counter(renders)
    wanted = Counter(expected)
    missing = sorted(call for call, count in wanted.items() if actual[call] < count)
    extra = sorted(call for call, count in actual.items() if count > wanted[call])
    repeated = sorted(call for call, count in actual.items() if count > 1)
    return {"missing": missing, "extra": extra, "repeated": repeated}


def is_first(sample):
    return sample.get("first") is True or sample.get("index") == 1


def warm_times(samples):
    times = []
    for sample in samples:
        if incomplete_reason(sample) or is_first(sample):
            continue
        if time_class(sample) != "measured":
            continue
        times.append(sample["totalMs"])
    return times


def group_report(width, samples):
    complete = []
    rejected = 0
    for sample in samples:
        if incomplete_reason(sample):
            rejected += 1
        else:
            complete.append(sample)
    warm = warm_times(samples)
    first = next((sample for sample in samples if is_first(sample)), samples[0] if samples else None)
    first_class = None if first is None else (incomplete_reason(first) and "incomplete") or time_class(first)
    first_ms = first.get("totalMs") if first and first_class == "measured" else None
    warm_p95 = nearest_p95(warm)
    misses = [sample for sample in complete if not is_first(sample) and time_class(sample) == "miss"]
    unmeasured = [sample for sample in complete if time_class(sample) == "unmeasured"]
    return {
        "width": width,
        "n": len(complete),
        "rejectedIncomplete": rejected,
        "unmeasured": len(unmeasured),
        "visible": sum(sample["visible"] is True and time_class(sample) == "measured" for sample in complete),
        "within66": sum(sample["within66"] is True and time_class(sample) == "measured" for sample in complete),
        "modelAgrees": sum(sample["modelAgrees"] is True for sample in complete),
        "warmN": len(warm),
        "warmMedianMs": median(warm),
        "warmP95Ms": warm_p95,
        "p95ExcludesMisses": bool(misses or unmeasured or rejected),
        "p95ExcludesFirst": True,
        "firstMs": first_ms,
        "firstTimeClass": first_class,
        "firstIsP95": False,
        "firstEqualsWarmP95": first_ms is not None and first_ms == warm_p95,
        "renderUnique": [sample.get("uniqueRenders") for sample in complete],
    }


def transition(full_sample, lane_sample):
    if full_sample is None or lane_sample is None:
        return "unpaired"
    full_class = time_class(full_sample) if not incomplete_reason(full_sample) else "incomplete"
    lane_class = time_class(lane_sample) if not incomplete_reason(lane_sample) else "incomplete"
    if "unmeasured" in (full_class, lane_class):
        return "unmeasured"
    if "incomplete" in (full_class, lane_class):
        return "incomplete"
    if full_class != "measured" or lane_class != "measured":
        return "miss"
    full_pass = bool(full_sample.get("within66"))
    lane_pass = bool(lane_sample.get("within66"))
    if not full_pass and lane_pass:
        return "miss-to-pass"
    if full_pass and not lane_pass:
        return "pass-to-miss"
    return "same"


def document_identity(document):
    if not isinstance(document, dict):
        return None
    population = document.get("population")
    base = document.get("baseModelHash")
    if not isinstance(population, str) or population == "":
        return None
    if not isinstance(base, str) or base == "":
        return None
    screen = document.get("screen")
    return {
        "population": population,
        "baseModelHash": base,
        "screen": screen if isinstance(screen, str) and screen != "" else None,
    }


def mapping_of(sample):
    """Read recorded {card, renderer} pairs. Parallel arrays are not a map."""
    rows = sample.get("cardRenderers") if isinstance(sample, dict) else None
    if not isinstance(rows, list):
        return None
    found = {}
    for row in rows:
        if not isinstance(row, dict):
            return None
        card = row.get("card")
        renderer = row.get("renderer")
        if not isinstance(card, str) or card == "" or not isinstance(renderer, str) or renderer == "":
            return None
        if card in found and found[card] != renderer:
            return None
        found[card] = renderer
    return found


def count_faults(actual, expected):
    if not isinstance(actual, list) or any(not isinstance(call, str) or call == "" for call in actual):
        return None
    if any(not isinstance(call, str) or call == "" for call in expected):
        return None
    actual_counts = Counter(actual)
    wanted = Counter(expected)
    return {
        "missing": sorted(call for call, count in wanted.items() if actual_counts[call] < count),
        "extra": sorted(call for call, count in actual_counts.items() if count > wanted[call]),
        "repeated": sorted(call for call, count in actual_counts.items() if count > 1),
    }


def mounted_ids(sample):
    mounted = sample.get("mountedBefore")
    if not isinstance(mounted, list) or not mounted:
        return None
    if any(not isinstance(card, str) or card == "" for card in mounted):
        return None
    if len(mounted) != len(set(mounted)):
        return None
    return mounted


def source_file(sample):
    file_name = sample.get("file")
    if file_name is None:
        return None
    if not isinstance(file_name, str) or file_name == "":
        return False
    return file_name


def claim_decision(lane_sample, full_sample, stale, extra, lane_document, full_document):
    blank = {"allowed": False, "reason": "unpaired", "expected": None, "faults": None, "base": None, "mappingKnown": False}
    if lane_sample is None or full_sample is None:
        return blank
    if incomplete_reason(lane_sample) or incomplete_reason(full_sample):
        return {**blank, "reason": "incomplete"}
    if time_class(lane_sample) != "measured" or time_class(full_sample) != "measured":
        return {**blank, "reason": "not-measured"}
    if lane_sample.get("visible") is not True or lane_sample.get("modelAgrees") is not True:
        return {**blank, "reason": "lane-model"}
    if stale or extra:
        return {**blank, "reason": "changed-cards"}
    lane_id = document_identity(lane_document)
    full_id = document_identity(full_document)
    if (
        lane_id is None
        or full_id is None
        or lane_id["population"] != full_id["population"]
        or lane_id["screen"] != full_id["screen"]
    ):
        return {**blank, "reason": "workload"}
    lane_file = source_file(lane_sample)
    full_file = source_file(full_sample)
    if lane_file is False or full_file is False or lane_file != full_file:
        return {**blank, "reason": "workload"}
    if lane_id["baseModelHash"] != full_id["baseModelHash"]:
        return {**blank, "reason": "base-model"}
    base = lane_id["baseModelHash"]
    if full_sample.get("modelAgrees") is not True:
        return {**blank, "reason": "full-model", "base": base}
    lane_map = mapping_of(lane_sample)
    full_map = mapping_of(full_sample)
    if lane_map is None or full_map is None:
        return {**blank, "reason": "unknown-mapping", "base": base}
    if lane_map != full_map:
        return {**blank, "reason": "mapping-mismatch", "base": base}
    mounted = mounted_ids(full_sample)
    changed = changed_ids(full_sample)
    if mounted is None or any(not isinstance(card, str) or card == "" for card in changed) or len(changed) != len(set(changed)):
        return {**blank, "reason": "unknown-mapping", "base": base}
    if any(card not in mounted for card in changed):
        return {**blank, "reason": "changed-cards", "base": base}
    if any(card not in full_map for card in mounted):
        return {**blank, "reason": "unknown-mapping", "base": base}
    mounted_renderers = [full_map[card] for card in mounted]
    changed_renderers = [full_map[card] for card in changed]
    if len(set(mounted_renderers)) != len(mounted_renderers) or len(set(changed_renderers)) != len(changed_renderers):
        return {**blank, "reason": "renderer-not-distinct", "base": base, "expected": changed_renderers, "mappingKnown": True}
    full_faults = count_faults(full_sample.get("renders"), mounted_renderers)
    if full_faults is None or full_faults["missing"] or full_faults["extra"] or full_faults["repeated"]:
        return {**blank, "reason": "full-render", "base": base, "expected": changed_renderers, "mappingKnown": True}
    lane_faults = count_faults(lane_sample.get("renders"), changed_renderers)
    if lane_faults is None or lane_faults["missing"] or lane_faults["extra"] or lane_faults["repeated"]:
        return {
            "allowed": False,
            "reason": "selective-render",
            "expected": changed_renderers,
            "faults": lane_faults,
            "base": base,
            "mappingKnown": True,
        }
    return {
        "allowed": True,
        "reason": "ok",
        "expected": changed_renderers,
        "faults": lane_faults,
        "base": base,
        "mappingKnown": True,
    }


def index_lanes(lanes):
    indexed = {}
    duplicates = []
    for name, document in lanes.items():
        population = document.get("population")
        for row in document.get("rows") or []:
            width = row.get("width")
            for sample in row.get("samples") or []:
                key = (population, width, sample.get("id") if isinstance(sample, dict) else None, sample.get("index") if isinstance(sample, dict) else None)
                slot = indexed.setdefault(key, {})
                if name in slot:
                    duplicates.append({"workload": population, "width": width, "id": key[2], "index": key[3], "lane": name})
                    slot[name] = {"duplicate": True, "id": key[2], "index": key[3], "visible": False, "renders": None, "changedCards": None, "modelAgrees": False, "within66": False}
                else:
                    slot[name] = sample
    return indexed, duplicates


def score(root):
    root = Path(root)
    lanes = {}
    for name in LANES:
        path = root / name / "result.json"
        if path.is_file():
            lanes[name] = load(path)
    report = {
        "role": "invalidation-paired-score",
        "warmExcludesFirst": True,
        "lanes": {},
        "changedIds": [],
        "pairs": [],
        "duplicateKeys": [],
    }
    for name, document in lanes.items():
        groups = []
        for row in document.get("rows") or []:
            groups.append(group_report(row.get("width"), row.get("samples") or []))
        report["lanes"][name] = {"population": document.get("population"), "groups": groups}

    indexed, duplicates = index_lanes(lanes)
    report["duplicateKeys"] = duplicates
    for key in sorted(indexed, key=lambda item: (str(item[0]), str(item[1]), str(item[2]), item[3] if isinstance(item[3], int) else -1)):
        population, width, sample_id, index = key
        present = indexed[key]
        by_lane = {}
        for name in LANES:
            sample = present.get(name)
            if isinstance(sample, dict) and isinstance(sample.get("changedCards"), list):
                by_lane[name] = changed_ids(sample)
        report["changedIds"].append(
            {
                "workload": population,
                "width": width,
                "id": sample_id,
                "index": index,
                "lanes": by_lane,
            }
        )
        full = present.get("full")
        full_ids = changed_ids(full) if isinstance(full, dict) else None
        for name in ("route", "neutral"):
            sample = present.get(name)
            if sample is None and full is None:
                continue
            if sample is None:
                continue
            lane_ids = changed_ids(sample) if isinstance(sample, dict) else []
            if full_ids is None:
                stale, extra = [], []
            else:
                stale = [card_id for card_id in full_ids if card_id not in lane_ids]
                extra = [card_id for card_id in lane_ids if card_id not in full_ids]
            faults = render_faults(sample) if isinstance(sample, dict) else None
            observed = observation_of(sample) if isinstance(sample, dict) else None
            lane_class = "incomplete" if not isinstance(sample, dict) or incomplete_reason(sample) else time_class(sample)
            full_class = None if full is None else ("incomplete" if incomplete_reason(full) else time_class(full))
            decision = claim_decision(
                sample if isinstance(sample, dict) else None,
                full if isinstance(full, dict) else None,
                stale,
                extra,
                lanes.get(name),
                lanes.get("full"),
            )
            selective = decision["faults"]
            report["pairs"].append(
                {
                    "workload": population,
                    "lane": name,
                    "width": width,
                    "index": index,
                    "first": bool(isinstance(sample, dict) and is_first(sample)),
                    "id": sample_id,
                    "pairComplete": full is not None and sample is not None and full_class != "incomplete" and lane_class != "incomplete",
                    "fullMs": full.get("totalMs") if isinstance(full, dict) and full_class == "measured" else None,
                    "laneMs": sample.get("totalMs") if isinstance(sample, dict) and lane_class == "measured" else None,
                    "fullRecordedMs": full.get("totalMs") if isinstance(full, dict) else None,
                    "recordedMs": sample.get("totalMs") if isinstance(sample, dict) else None,
                    "timeClass": lane_class,
                    "fullTimeClass": full_class,
                    "fullWithin66": bool(isinstance(full, dict) and full.get("within66")) if full_class == "measured" else False,
                    "laneWithin66": bool(sample.get("within66")) if isinstance(sample, dict) and lane_class == "measured" else False,
                    "transition": transition(full if isinstance(full, dict) else None, sample if isinstance(sample, dict) else None),
                    "visible": bool(isinstance(sample, dict) and sample.get("visible")) if lane_class == "measured" else False,
                    "modelAgrees": bool(isinstance(sample, dict) and sample.get("modelAgrees")),
                    "changedIds": lane_ids,
                    "fullChangedIds": full_ids,
                    "staleCards": stale,
                    "extraCards": extra,
                    "missingRenders": None if faults is None else faults["missing"],
                    "extraRenders": None if faults is None else faults["extra"],
                    "repeatedRenders": None if faults is None else faults["repeated"],
                    "uniqueRenders": sample.get("uniqueRenders") if isinstance(sample, dict) else None,
                    "serverScreens": (sample.get("invalidation") or {}).get("affectedScreens") if isinstance(sample, dict) and isinstance(sample.get("invalidation"), dict) else None,
                    "serverReason": (sample.get("invalidation") or {}).get("reason") if isinstance(sample, dict) and isinstance(sample.get("invalidation"), dict) else None,
                    "observation": observed,
                    "expectedRenderers": decision["expected"],
                    "selectiveMissing": None if selective is None else selective["missing"],
                    "selectiveExtra": None if selective is None else selective["extra"],
                    "selectiveRepeated": None if selective is None else selective["repeated"],
                    "fullModelAgrees": bool(isinstance(full, dict) and full.get("modelAgrees") is True),
                    "baseModelHash": decision["base"],
                    "mappingKnown": decision["mappingKnown"],
                    "speedClaimReason": decision["reason"],
                    "speedClaimAllowed": decision["allowed"],
                }
            )
    return report


def main():
    root = Path(sys.argv[1])
    report = score(root)
    out = root / "summary.json"
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(out)


if __name__ == "__main__":
    main()
