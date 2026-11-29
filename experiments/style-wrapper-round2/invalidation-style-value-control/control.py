#!/usr/bin/env python3
"""Replay inherited-style fan-out with declaration source positions ignored.

The neutral lane is cause.neutral_stages, the transcription of select_invalidation
in experiments/style-wrapper-round2/invalidation-paired/overlay.py. This script
substitutes only the style-list equality used by that gate. It reads the
committed frozen shadcn-admin models and does not rewrite them, the overlay,
or product source. It does not time a cohort.
"""

import copy
import gzip
import hashlib
import json
import sys
from pathlib import Path


HERE = Path(__file__).resolve().parent
ROUND = HERE.parent
CAUSE_DIR = ROUND / "invalidation-admin-button-cause"
FROZEN = CAUSE_DIR / "evidence"
sys.path.insert(0, str(CAUSE_DIR))

import cause  # noqa: E402


BEFORE_GZ_SHA256 = "a4d54b10b90342df5fa0008c937ff3af411860c45a3ee5544f6ab709ac7484f0"
AFTER_GZ_SHA256 = "a2340156001f24d9aa2bcba1f0c64a94a655b967a020611e903dcfd402ee8451"
PRODUCT_PIN = "0234313be1325619abf88a34d38d9b38507963cc"
COLOR_BEFORE = "#62748e"
COLOR_AFTER = "#112233"


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_gzip(path):
    with gzip.open(path, "rt", encoding="utf-8") as handle:
        return json.load(handle)


def project_declaration(declaration):
    """Drop from.location only. Keep property, value, when, provenance text, and any other key."""
    if not isinstance(declaration, dict):
        return declaration
    projected = dict(declaration)
    source = projected.get("from")
    if isinstance(source, dict):
        projected["from"] = {key: value for key, value in source.items() if key != "location"}
    return projected


def project_unresolved(entry):
    """Drop the unresolved declaration's source location. Keep syntax, text, and reason."""
    if not isinstance(entry, dict):
        return entry
    return {key: value for key, value in entry.items() if key != "location"}


def projected_styles(declarations):
    return [project_declaration(declaration) for declaration in declarations]


def projected_unresolved(entries):
    return [project_unresolved(entry) for entry in entries]


def styles_equal_full(left, right):
    return left == right


def styles_equal_ignoring_positions(left, right):
    return projected_styles(left) == projected_styles(right)


def unresolved_equal_full(left, right):
    return left == right


def unresolved_equal_ignoring_positions(left, right):
    return projected_unresolved(left) == projected_unresolved(right)


def _multiset(items, project):
    return sorted(json.dumps(project(item), sort_keys=True) for item in items)


def styles_equal_ignoring_positions_and_order(left, right):
    return _multiset(left, project_declaration) == _multiset(right, project_declaration)


def unresolved_equal_ignoring_positions_and_order(left, right):
    return _multiset(left, project_unresolved) == _multiset(right, project_unresolved)


def make_style_predicates(styles_equal, unresolved_equal):
    def node_style_changed(old, new):
        if old.get("kind") != new.get("kind"):
            return False
        kind = old.get("kind")
        if kind == "element":
            return (
                not styles_equal(old.get("style") or [], new.get("style") or [])
                or not unresolved_equal(old.get("unresolvedStyle") or [], new.get("unresolvedStyle") or [])
                or child_style_changed(old.get("children") or [], new.get("children") or [])
            )
        if kind in ("fragment", "instance"):
            return child_style_changed(old.get("children") or [], new.get("children") or [])
        return False

    def child_style_changed(left, right):
        if len(left) != len(right):
            return any(cause.node_has_style(node) for node in left) or any(
                cause.node_has_style(node) for node in right
            )
        return any(node_style_changed(before, after) for before, after in zip(left, right))

    return node_style_changed, child_style_changed


def replay(old, new, styles_equal, unresolved_equal, scan_changed=None):
    """Run the committed neutral transcription under one style equality."""
    node_style_changed, child_style_changed = make_style_predicates(styles_equal, unresolved_equal)
    saved = (cause.node_style_changed, cause.child_style_changed)
    cause.node_style_changed = node_style_changed
    cause.child_style_changed = child_style_changed
    try:
        scan = scan_changed if scan_changed is not None else [cause.EDITED_FILE]
        stages = cause.neutral_stages(old, new, scan)
        independent = cause.independent_attribution(old, new, scan)
    finally:
        cause.node_style_changed, cause.child_style_changed = saved
    return stages, independent


def replay_named(old, new, name):
    if name == "full-record":
        pair = (styles_equal_full, unresolved_equal_full)
    elif name == "ignore-declaration-positions":
        pair = (styles_equal_ignoring_positions, unresolved_equal_ignoring_positions)
    elif name == "ignore-positions-and-order":
        pair = (styles_equal_ignoring_positions_and_order, unresolved_equal_ignoring_positions_and_order)
    else:
        raise ValueError(name)
    return replay(old, new, pair[0], pair[1])


def affected(stages, independent):
    agreement = cause.compare_attributions(stages, independent)
    return {
        "reason": stages["reason"],
        "direct": stages["direct"],
        "styleGate": stages["styleGate"],
        "components": stages["components"],
        "screens": stages["screens"],
        "inheritedInserts": stages["inheritedInserts"],
        "sharedInserts": stages["sharedInserts"],
        "buttonInsertedBy": stages["button"]["insertedBy"],
        "screensDependingOnButton": stages["screensDependingOnButton"],
        "screensWithoutButton": stages["screensWithoutButton"],
        "stageAgreesWithIndependentPredicates": agreement["insertedByAgrees"]
        and agreement["componentsAgree"]
        and agreement["screensAgree"],
    }


def compare_policies(old_model, new_model):
    full_stages, full_independent = replay_named(old_model, new_model, "full-record")
    next_stages, next_independent = replay_named(old_model, new_model, "ignore-declaration-positions")
    old_components = full_stages["components"]
    new_components = next_stages["components"]
    old_screens = full_stages["screens"]
    new_screens = next_stages["screens"]
    return {
        "old": affected(full_stages, full_independent),
        "new": affected(next_stages, next_independent),
        "componentsOnlyInOld": sorted(set(old_components) - set(new_components)),
        "componentsOnlyInNew": sorted(set(new_components) - set(old_components)),
        "screensOnlyInOld": sorted(set(old_screens) - set(new_screens)),
        "screensOnlyInNew": sorted(set(new_screens) - set(old_screens)),
    }


def component(model, component_id):
    for item in model.get("components") or []:
        if item["id"] == component_id:
            return item
    raise KeyError(component_id)


def walk_elements(node, path, visit):
    if not isinstance(node, dict):
        return
    kind = node.get("kind")
    if kind == "element":
        visit(node, path)
        for index, child in enumerate(node.get("children") or []):
            walk_elements(child, f"{path}.children[{index}]", visit)
    elif kind in ("fragment", "instance"):
        for index, child in enumerate(node.get("children") or []):
            walk_elements(child, f"{path}.children[{index}]", visit)


def declaration_inventory(model):
    keys = set()
    from_keys = set()
    when_count = 0
    important_count = 0
    priority_count = 0
    count = 0

    def visit(value):
        nonlocal when_count, important_count, priority_count, count
        if isinstance(value, dict):
            if "property" in value and "from" in value and isinstance(value.get("from"), dict):
                count += 1
                keys.update(value.keys())
                from_keys.update(value["from"].keys())
                if "when" in value:
                    when_count += 1
                if "important" in value or "important" in value["from"]:
                    important_count += 1
                if "priority" in value or "priority" in value["from"]:
                    priority_count += 1
            for child in value.values():
                visit(child)
        elif isinstance(value, list):
            for child in value:
                visit(child)

    visit(model)
    return {
        "declarationCount": count,
        "keys": sorted(keys),
        "fromKeys": sorted(from_keys),
        "whenCount": when_count,
        "importantCount": important_count,
        "priorityCount": priority_count,
        "prioritySupported": important_count > 0 or priority_count > 0,
        "orderSupported": True,
    }


def style_position_delta(before, after):
    """Numeric from.location deltas on ForbiddenError style declarations, paired in order."""
    deltas = set()
    unequal_elements = 0
    equal_after_projection = 0

    def lists_for(model):
        found = []

        def visit(node, path):
            found.append((path, node.get("style") or [], node.get("unresolvedStyle") or []))

        walk_elements(component(model, cause.FORBIDDEN)["root"], "root", visit)
        return found

    left = lists_for(before)
    right = lists_for(after)
    if len(left) != len(right):
        return {"aligned": False, "beforeElements": len(left), "afterElements": len(right)}
    for (path, old_styles, old_unresolved), (_, new_styles, new_unresolved) in zip(left, right):
        if old_styles == new_styles and old_unresolved == new_unresolved:
            continue
        unequal_elements += 1
        if projected_styles(old_styles) == projected_styles(new_styles) and projected_unresolved(
            old_unresolved
        ) == projected_unresolved(new_unresolved):
            equal_after_projection += 1
        for old_declaration, new_declaration in zip(old_styles, new_styles):
            old_location = (old_declaration.get("from") or {}).get("location") or {}
            new_location = (new_declaration.get("from") or {}).get("location") or {}
            for key in ("line", "column", "start", "end"):
                if isinstance(old_location.get(key), int) and isinstance(new_location.get(key), int):
                    deltas.add(new_location[key] - old_location[key])
    return {
        "aligned": True,
        "unequalStyleElements": unequal_elements,
        "equalOnceDeclarationPositionsAreIgnored": equal_after_projection,
        "locationDeltas": sorted(deltas),
    }


def mutate_resolved_color(model):
    """Change the muted-foreground resolved color. Leave token, provenance, and location in place."""
    copied = copy.deepcopy(model)
    found = []

    def visit(node, path):
        for index, declaration in enumerate(node.get("style") or []):
            value = declaration.get("value") or {}
            resolved = value.get("resolved") or {}
            if declaration.get("property") != "color" or resolved.get("value") != COLOR_BEFORE:
                continue
            resolved["value"] = COLOR_AFTER
            found.append(
                {
                    "path": f"{path}.style[{index}]",
                    "property": "color",
                    "token": value.get("token"),
                    "fromText": (declaration.get("from") or {}).get("text"),
                    "fromSyntax": (declaration.get("from") or {}).get("syntax"),
                    "location": copy.deepcopy((declaration.get("from") or {}).get("location")),
                    "resolvedBefore": COLOR_BEFORE,
                    "resolvedAfter": COLOR_AFTER,
                }
            )

    walk_elements(component(copied, cause.FORBIDDEN)["root"], "root", visit)
    if len(found) != 1:
        raise RuntimeError(f"expected one resolved color edit, found {len(found)}")
    return copied, found[0]


def direction_records(model):
    records = []

    def visit(node, path):
        styles = node.get("style") or []
        directions = []
        for index, declaration in enumerate(styles):
            if declaration.get("property") != "direction":
                continue
            value = declaration.get("value") or {}
            directions.append(
                {
                    "index": index,
                    "value": value.get("value"),
                    "fromText": (declaration.get("from") or {}).get("text"),
                    "location": copy.deepcopy((declaration.get("from") or {}).get("location")),
                }
            )
        if len(directions) >= 2:
            records.append({"path": path, "declarations": directions, "winner": directions[-1]["value"]})

    walk_elements(component(model, cause.FORBIDDEN)["root"], "root", visit)
    return records


def mutate_direction_order(model):
    """Swap the row and column declarations. Each declaration keeps its value, provenance, and location."""
    copied = copy.deepcopy(model)
    target = None

    def visit(node, path):
        nonlocal target
        styles = node.get("style") or []
        indexes = [index for index, declaration in enumerate(styles) if declaration.get("property") == "direction"]
        if len(indexes) < 2 or target is not None:
            return
        values = [(styles[index].get("value") or {}).get("value") for index in indexes]
        if values != ["row", "column"]:
            return
        first, second = indexes[0], indexes[1]
        styles[first], styles[second] = styles[second], styles[first]
        target = {"path": path, "indexes": [first, second]}

    walk_elements(component(copied, cause.FORBIDDEN)["root"], "root", visit)
    if target is None:
        raise RuntimeError("expected one row-then-column direction pair on ForbiddenError")
    before = direction_records(model)
    after = direction_records(copied)
    if len(before) != 1 or len(after) != 1:
        raise RuntimeError(f"expected one duplicate direction element, found {len(before)} then {len(after)}")
    return copied, {
        "path": target["path"],
        "indexes": target["indexes"],
        "before": before[0]["declarations"],
        "after": after[0]["declarations"],
        "winnerBefore": before[0]["winner"],
        "winnerAfter": after[0]["winner"],
        "renderer": "apps/canvas/src/features/model/modelDocument.ts applies each declaration with setProperty in list order. direction maps to flex-direction, so the later declaration wins.",
    }


def provenance_witness(model):
    witness = None

    def visit(node, path):
        nonlocal witness
        if witness is not None:
            return
        styles = node.get("style") or []
        if not styles:
            return
        source = styles[0].get("from") or {}
        witness = {
            "path": f"{path}.style[0]",
            "property": styles[0].get("property"),
            "syntax": source.get("syntax"),
            "text": source.get("text"),
            "location": copy.deepcopy(source.get("location")),
        }

    walk_elements(component(model, cause.FORBIDDEN)["root"], "root", visit)
    return witness


def model_digest(model):
    payload = json.dumps(model, sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(payload).hexdigest()


def load_frozen_pair():
    before_path = FROZEN / "before.json.gz"
    after_path = FROZEN / "after.json.gz"
    before_hash = sha256(before_path)
    after_hash = sha256(after_path)
    if before_hash != BEFORE_GZ_SHA256 or after_hash != AFTER_GZ_SHA256:
        raise RuntimeError("frozen gzip hash does not match the committed button-cause evidence")
    return {
        "before": load_gzip(before_path),
        "after": load_gzip(after_path),
        "beforeGzSha256": before_hash,
        "afterGzSha256": after_hash,
        "beforeGz": "experiments/style-wrapper-round2/invalidation-admin-button-cause/evidence/before.json.gz",
        "afterGz": "experiments/style-wrapper-round2/invalidation-admin-button-cause/evidence/after.json.gz",
    }


def build_report(frozen=None):
    frozen = frozen or load_frozen_pair()
    before = frozen["before"]
    after = frozen["after"]
    before_digest = model_digest(before)
    after_digest = model_digest(after)
    witness_before = provenance_witness(before)
    inventory = declaration_inventory(before)
    title = compare_policies(before, after)
    mapped_only, _mapped_independent = replay(
        before, after, styles_equal_ignoring_positions, unresolved_equal_full
    )
    title["mappedDeclarationPositionsAloneMatchTheIntervention"] = (
        mapped_only["styleGate"] == title["new"]["styleGate"]
        and mapped_only["components"] == title["new"]["components"]
        and mapped_only["screens"] == title["new"]["screens"]
    )
    colored, color_edit = mutate_resolved_color(after)
    value_case = compare_policies(after, colored)
    ordered, order_edit = mutate_direction_order(after)
    order_case = compare_policies(after, ordered)
    discarded_stages, discarded_independent = replay_named(after, ordered, "ignore-positions-and-order")
    order_case["orderDiscarded"] = affected(discarded_stages, discarded_independent)
    order_case["sameProjectedDeclarationMultiset"] = True
    unchanged = model_digest(before) == before_digest and model_digest(after) == after_digest
    witness_after = provenance_witness(before)
    return {
        "role": "invalidation-style-value-control",
        "productPin": PRODUCT_PIN,
        "overlay": "experiments/style-wrapper-round2/invalidation-paired/overlay.py select_invalidation",
        "transcription": "experiments/style-wrapper-round2/invalidation-admin-button-cause/cause.py neutral_stages",
        "intervention": "Ignore only declaration source positions when deciding whether a style change fans out through contained component instances. Compare property, value, when, from.syntax, from.text, and list order. Leave those fields, and from.location, stored on the model.",
        "inputs": {
            "beforeGz": frozen["beforeGz"],
            "afterGz": frozen["afterGz"],
            "beforeGzSha256": frozen["beforeGzSha256"],
            "afterGzSha256": frozen["afterGzSha256"],
            "editedFile": cause.EDITED_FILE,
            "scanChanged": [cause.EDITED_FILE],
        },
        "inventory": inventory,
        "provenanceRetained": {
            "modelsUnchanged": unchanged,
            "beforeDigest": before_digest,
            "afterDigest": after_digest,
            "witnessBefore": witness_before,
            "witnessAfterReport": witness_after,
            "witnessAgrees": witness_before == witness_after,
        },
        "titleOnly": {
            "pair": "committed frozen before.json.gz against after.json.gz",
            "positionDelta": style_position_delta(before, after),
            **title,
        },
        "valueChange": {
            "pair": "frozen after model against a copy whose resolved color value changed",
            "edit": color_edit,
            "extracted": False,
            **value_case,
        },
        "order": {
            "pair": "frozen after model against a copy whose two direction declarations were swapped",
            "edit": order_edit,
            "extracted": False,
            **order_case,
        },
        "priority": {
            "supported": inventory["prioritySupported"],
            "reason": "Schema v1 styleDeclaration stores property, value, optional when, and from. The frozen admin declarations have property, value, and from. None has when, important, or priority, so a same-value priority change cannot be represented on this pair.",
        },
        "limitations": [
            "The value and order pairs are edits of the frozen after model inside this process. They are not new extractor output.",
            "Priority and importance are absent, so this run has no priority counterexample.",
            "when is compared when present. This frozen model has no when on a declaration.",
            "The shared-importer step is unchanged. A closed style gate still selects RouteComponent and the six route screens.",
            "The fan-out walks component instances contained by ForbiddenError. It is not a computed CSS inherit walk.",
            "from.syntax and from.text stay in the comparison. A provenance-text change with the same value and order would still open the gate.",
            "No product source was edited and no save-to-visible time was measured.",
        ],
    }


def main():
    report = build_report()
    destination = HERE / "evidence" / "report.json"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(json.dumps(report, indent=2) + "\n")
    summary = {
        "report": str(destination),
        "titleComponentsDropped": report["titleOnly"]["componentsOnlyInOld"],
        "titleScreensDropped": report["titleOnly"]["screensOnlyInOld"],
        "valueSetsEqual": report["valueChange"]["componentsOnlyInOld"] == []
        and report["valueChange"]["screensOnlyInOld"] == [],
        "orderSetsEqual": report["order"]["componentsOnlyInOld"] == [] and report["order"]["screensOnlyInOld"] == [],
        "orderDiscardedOmitsButton": cause.BUTTON not in report["order"]["orderDiscarded"]["components"],
        "prioritySupported": report["priority"]["supported"],
        "modelsUnchanged": report["provenanceRetained"]["modelsUnchanged"],
    }
    json.dump(summary, sys.stdout, indent=2)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
