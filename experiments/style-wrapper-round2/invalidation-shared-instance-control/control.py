#!/usr/bin/env python3
"""Why an edit of route:/403 also refreshes five unchanged error cards.

The memo key is the single variable. One function reads either
affectedComponents by component id or affectedScreens by instance id.
Shared parent context and an edited-screen-only key are separate checks.
This script reads committed evidence. It does not time a cohort or edit
product source.
"""

import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
PIN = "0234313be1325619abf88a34d38d9b38507963cc"
FIXTURE = "e16c87f213a5ba5e45964e9b67c792105ec74d26"
ROUTE_COMPONENT = "src/routes/_authenticated/errors/$error.tsx#RouteComponent"
FORBIDDEN = "src/features/errors/forbidden.tsx#ForbiddenError"
EDITED = "route:/403"
EXTRAS = (
    "route:/errors/forbidden",
    "route:/errors/internal-server-error",
    "route:/errors/maintenance-error",
    "route:/errors/not-found",
    "route:/errors/unauthorized",
)


class LaneKeys:
    """invalidationRenderKey from invalidation-paired/overlay.py.

    `source` is the only switch. `component` stores affectedComponents and
    is looked up by component id. `screen` stores affectedScreens and is
    looked up by instance id. A full lane returns the model object.
    """

    def __init__(self):
        self.stable = {}
        self.lane_mode = {}
        self.lane_tokens = {}

    def remember(self, model, patch, source):
        lane = patch.get("invalidationLane", "route")
        self.lane_mode[id(model)] = lane
        if lane == "full":
            return
        if source == "component":
            names = patch.get("affectedComponents", [])
        elif source == "screen":
            names = patch.get("affectedScreens", [])
        else:
            raise ValueError(source)
        self.lane_tokens[id(model)] = {name: {"id": name} for name in names}

    def key(self, model, identity):
        if self.lane_mode.get(id(model)) == "full":
            return model
        assigned = self.lane_tokens.get(id(model), {}).get(identity)
        if assigned is not None:
            return assigned
        token = self.stable.get(identity)
        if token is None:
            token = {"root": identity}
            self.stable[identity] = token
        return token


def refreshed(mounted, component_of, patch, source):
    """Cards whose memo key changes after one patch. Order follows `mounted`."""
    keys = LaneKeys()
    before = object()
    previous = {}
    for card in mounted:
        identity = component_of[card] if source == "component" else card
        previous[card] = keys.key(before, identity)
    after = object()
    keys.remember(after, patch, source)
    chosen = []
    tokens = {}
    for card in mounted:
        identity = component_of[card] if source == "component" else card
        token = keys.key(after, identity)
        tokens[card] = token
        if token is not previous[card]:
            chosen.append(card)
    return chosen, tokens


def load_json(path):
    return json.loads(path.read_text())


def admin_pairs(document):
    for workload in document["workloads"]:
        if workload.get("id") == "shadcn-admin":
            pairs = workload.get("pairs")
            if not isinstance(pairs, list) or not pairs:
                raise RuntimeError("shadcn-admin map has no pairs")
            return {row["id"]: row["component"] for row in pairs}
    raise RuntimeError("shadcn-admin map is absent")


def samples_of(document):
    found = []
    for row in document["rows"]:
        for sample in row["samples"]:
            found.append((row["width"], sample))
    return found


def patch_of(sample):
    event = sample["invalidation"]
    wire = sample["wire"]
    return {
        "invalidationLane": event["lane"],
        "reason": event["reason"],
        "affectedComponents": list(event["affectedComponents"]),
        "affectedScreens": list(event["affectedScreens"]),
        "affectedFiles": list(event["affectedFiles"]),
        "wireComponents": list(wire["affectedComponents"]),
        "wireScreens": list(wire["affectedScreens"]),
    }


def comparison_index(document):
    found = {}
    for row in document["rows"]:
        if row.get("workload") != "shadcn-admin":
            continue
        found[(row["lane"], row["width"], row["index"])] = row
    return found


def observe():
    comparison = comparison_index(
        load_json(ROOT / "invalidation-renderer-entry" / "evidence" / "comparison.json")
    )
    component_of = admin_pairs(
        load_json(
            ROOT
            / "invalidation-paired"
            / "evidence"
            / "style-cohort-warm"
            / "route-component-map.json"
        )
    )
    rows = []
    for lane in ("route", "neutral"):
        document = load_json(
            ROOT / "invalidation-workloads" / "evidence" / "shadcn-admin" / "text" / lane / "result.json"
        )
        for width, sample in samples_of(document):
            key = (lane, width, sample["index"])
            compared = comparison[key]
            patch = patch_of(sample)
            mounted = list(sample["mountedBefore"])
            by_component, component_tokens = refreshed(mounted, component_of, patch, "component")
            by_screen, _screen_tokens = refreshed(mounted, component_of, patch, "screen")
            returned = list(compared["returnedInstances"])
            extra_tokens = {id(component_tokens[card]) for card in EXTRAS if card in component_tokens}
            rows.append(
                {
                    "lane": lane,
                    "width": width,
                    "index": sample["index"],
                    "reason": patch["reason"],
                    "mounted": len(mounted),
                    "returned": returned,
                    "stale": list(compared["staleInstances"]),
                    "sharedComponents": compared["sharedComponents"],
                    "renders": list(sample["renders"]),
                    "affectedComponents": patch["affectedComponents"],
                    "affectedScreens": patch["affectedScreens"],
                    "affectedFiles": patch["affectedFiles"],
                    "wireMatchesEvent": patch["wireComponents"] == patch["affectedComponents"]
                    and patch["wireScreens"] == patch["affectedScreens"],
                    "byComponent": by_component,
                    "byScreen": by_screen,
                    "componentAgrees": by_component == returned,
                    "screenAgrees": by_screen == returned,
                    "parentAgrees": mounted == returned,
                    "editedScreenAgrees": [card for card in mounted if card == EDITED] == returned,
                    "extraShareOneToken": len(extra_tokens) == 1,
                    "editedTokenDiffers": id(component_tokens[EDITED]) not in extra_tokens,
                }
            )
    return {"pin": PIN, "fixture": FIXTURE, "componentOf": component_of, "rows": rows}


def summarize(observation):
    rows = observation["rows"]

    def take(lane):
        return [row for row in rows if row["lane"] == lane]

    def same(items):
        frozen = [json.dumps(item, sort_keys=True) for item in items]
        return len(set(frozen)) == 1

    route = take("route")
    neutral = take("neutral")
    route_screens = route[0]["affectedScreens"] if route else []
    neutral_screens = neutral[0]["affectedScreens"] if neutral else []
    route_components = route[0]["affectedComponents"] if route else []
    neutral_components = neutral[0]["affectedComponents"] if neutral else []
    returned = route[0]["returned"] if route else []
    screen_roots = {observation["componentOf"][card] for card in neutral_screens}
    extra_roots = {observation["componentOf"][card] for card in neutral_screens if card not in returned}
    return {
        "role": "invalidation-shared-instance-control",
        "pin": observation["pin"],
        "fixture": observation["fixture"],
        "rows": len(rows),
        "componentAgrees": sum(row["componentAgrees"] for row in rows),
        "screenAgrees": {
            "route": sum(row["screenAgrees"] for row in route),
            "neutral": sum(row["screenAgrees"] for row in neutral),
        },
        "parentAgrees": sum(row["parentAgrees"] for row in rows),
        "editedScreenAgrees": sum(row["editedScreenAgrees"] for row in rows),
        "wireMatchesEvent": sum(row["wireMatchesEvent"] for row in rows),
        "extraShareOneToken": sum(row["extraShareOneToken"] for row in rows),
        "editedTokenDiffers": sum(row["editedTokenDiffers"] for row in rows),
        "uniform": {
            "routeReason": same(row["reason"] for row in route),
            "neutralReason": same(row["reason"] for row in neutral),
            "routeComponents": same(row["affectedComponents"] for row in route),
            "neutralComponents": same(row["affectedComponents"] for row in neutral),
            "routeScreens": same(row["affectedScreens"] for row in route),
            "neutralScreens": same(row["affectedScreens"] for row in neutral),
            "returned": same(row["returned"] for row in rows),
            "stale": same(row["stale"] for row in rows),
            "renders": same(row["renders"] for row in rows),
        },
        "routeReason": route[0]["reason"] if route else None,
        "neutralReason": neutral[0]["reason"] if neutral else None,
        "routeComponents": route_components,
        "neutralComponents": neutral_components,
        "returned": returned,
        "stale": route[0]["stale"] if route else [],
        "renders": route[0]["renders"] if route else [],
        "sharedComponents": route[0]["sharedComponents"] if route else [],
        "routeScreens": route_screens,
        "neutralScreens": neutral_screens,
        "neutralScreensNotReturned": [card for card in neutral_screens if card not in returned],
        "routeFiles": route[0]["affectedFiles"] if route else [],
        "extraScreenRoots": sorted(extra_roots),
        "buttonIsScreenRoot": "src/components/ui/button.tsx#Button" in screen_roots,
        "mounted": route[0]["mounted"] if route else 0,
    }


def main():
    report = summarize(observe())
    out = Path(__file__).resolve().parent / "evidence"
    out.mkdir(exist_ok=True)
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(
        json.dumps(
            {
                "rows": report["rows"],
                "componentAgrees": report["componentAgrees"],
                "screenAgrees": report["screenAgrees"],
                "parentAgrees": report["parentAgrees"],
                "editedScreenAgrees": report["editedScreenAgrees"],
            }
        )
    )


if __name__ == "__main__":
    main()
