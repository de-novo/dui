#!/usr/bin/env python3
"""Why 18 of 20 historical full-lane AstroPaper edits recorded two memo walks.

The historical result files and the pinned overlay decide this. The script does
not launch a browser or write product source.
"""

import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
EVIDENCE = ROOT / "invalidation-workloads" / "evidence"
PIN = "0234313be1325619abf88a34d38d9b38507963cc"
SLEEP_MS = 150


def load_result(workload, lane):
    path = EVIDENCE / workload / "text" / lane / "result.json"
    return json.loads(path.read_text())


def samples_of(document):
    found = []
    for row in document["rows"]:
        for sample in row["samples"]:
            found.append((row["width"], sample))
    return found


def walk_shape(sample):
    renders = sample["renders"]
    unique = sample["uniqueRenders"]
    count = len(unique)
    sequential = False
    walks = None
    if count and len(renders) % count == 0:
        walks = len(renders) // count
        sequential = all(renders[index * count : (index + 1) * count] == unique for index in range(walks))
        if not sequential:
            walks = None
    return {
        "walks": walks,
        "sequential": sequential,
        "roots": count,
        "calls": len(renders),
    }


def revision_steps(document):
    revisions = [sample["wire"]["revision"] for _, sample in samples_of(document)]
    return [right - left for left, right in zip(revisions, revisions[1:])]


def extract_bounds(document):
    cold = [sample["extractMs"] for _, sample in samples_of(document) if sample["first"]]
    warm = [sample["extractMs"] for _, sample in samples_of(document) if not sample["first"]]
    return {"coldMin": min(cold), "coldMax": max(cold), "warmMin": min(warm), "warmMax": max(warm)}


class LaneKeys:
    """The overlay's lane key, transcribed from invalidation-paired/overlay.py."""

    def __init__(self):
        self.stable = {}
        self.lane_mode = {}
        self.lane_tokens = {}

    def remember(self, model, patch):
        lane = patch.get("invalidationLane", "route")
        self.lane_mode[id(model)] = lane
        if lane == "full":
            return
        self.lane_tokens[id(model)] = {component: {"id": component} for component in patch.get("affectedComponents", [])}

    def key(self, model, root):
        if self.lane_mode.get(id(model)) == "full":
            return model
        assigned = self.lane_tokens.get(id(model), {}).get(root)
        if assigned is not None:
            return assigned
        token = self.stable.get(root)
        if token is None:
            token = {"root": root}
            self.stable[root] = token
        return token


def apply_model_patch(model, patch, keys):
    """applyModelPatch returns a new object and then rememberInvalidation runs."""
    nxt = {"id": object(), "previous": model}
    keys.remember(nxt, patch)
    return nxt


def apply_response(model, raw, keys):
    """One poll response from useSourceModelHotReload.ts at 0234313.

    A snapshot that carries both a patch and a graph patch applies that patch
    once. Any other snapshot at a non-zero revision replaces the model through
    decodeModel and does not call rememberInvalidation. A patch response applies
    once. The caller performs one state update.
    """
    if raw.get("kind") == "snapshot" and raw.get("model") is not None:
        if raw.get("patch") is not None and raw.get("graphPatch") is not None:
            return apply_model_patch(model, raw["patch"], keys), "patch-on-snapshot"
        if raw.get("revision", 0) != 0:
            return {"decoded": object()}, "decode-snapshot"
        return model, "snapshot-ignored"
    if raw.get("kind") == "patch" and raw.get("patch") is not None:
        return apply_model_patch(model, raw["patch"], keys), "patch"
    return model, "unchanged"


def callback_runs(model, roots, responses):
    """Count useMemo callback runs. An unchanged key does not run the callback."""
    keys = LaneKeys()
    previous = {root: keys.key(model, root) for root in roots}
    runs = {root: [] for root in roots}
    kinds = []
    for raw in responses:
        model, kind = apply_response(model, raw, keys)
        kinds.append(kind)
        for root in roots:
            token = keys.key(model, root)
            if token is not previous[root]:
                runs[root].append(token)
                previous[root] = token
    return runs, kinds


def classify():
    astro = {lane: load_result("astro-paper", lane) for lane in ("full", "route", "neutral")}
    others = {
        workload: load_result(workload, "full") for workload in ("shadcn-store", "shadcn-admin")
    }
    full_rows = []
    for width, sample in samples_of(astro["full"]):
        shape = walk_shape(sample)
        mounted = sample["mountedBefore"]
        order = [card.replace("route:", "astro:", 1) for card in mounted] == sample["uniqueRenders"]
        full_rows.append(
            {
                "width": width,
                "index": sample["index"],
                "first": sample["first"],
                "walks": shape["walks"],
                "sequential": shape["sequential"],
                "roots": shape["roots"],
                "mounted": len(mounted),
                "mountOrder": order,
                "revision": sample["wire"]["revision"],
                "kind": sample["wire"]["kind"],
                "lane": sample["wire"]["lane"],
                "affected": len(sample["wire"]["affectedComponents"]),
            }
        )
    selective = {}
    for lane, document in astro.items():
        if lane == "full":
            continue
        selective[lane] = []
        for width, sample in samples_of(document):
            selective[lane].append(
                {
                    "width": width,
                    "index": sample["index"],
                    "first": sample["first"],
                    "renders": sample["renders"],
                    "affected": sample["wire"]["affectedComponents"],
                    "kind": sample["wire"]["kind"],
                    "revision": sample["wire"]["revision"],
                    "mounted": len(sample["mountedBefore"]),
                }
            )
    return {
        "pin": PIN,
        "sleepMs": SLEEP_MS,
        "astroFull": full_rows,
        "astroSelective": selective,
        "astroFullSteps": revision_steps(astro["full"]),
        "astroExtract": {lane: extract_bounds(document) for lane, document in astro.items()},
        "otherFull": {
            workload: {
                "steps": revision_steps(document),
                "calls": [walk_shape(sample)["calls"] for _, sample in samples_of(document)],
                "walks": [walk_shape(sample)["walks"] for _, sample in samples_of(document)],
                "kinds": sorted({sample["wire"]["kind"] for _, sample in samples_of(document)}),
                "extract": extract_bounds(document),
            }
            for workload, document in others.items()
        },
    }


def main():
    report = classify()
    out = Path(__file__).resolve().parent / "evidence"
    out.mkdir(exist_ok=True)
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    warm = [row for row in report["astroFull"] if not row["first"]]
    cold = [row for row in report["astroFull"] if row["first"]]
    print(
        json.dumps(
            {
                "coldWalks": [row["walks"] for row in cold],
                "warmWalks": sorted({row["walks"] for row in warm}),
                "warmCount": len(warm),
                "steps": sorted(set(report["astroFullSteps"])),
            }
        )
    )


if __name__ == "__main__":
    main()
