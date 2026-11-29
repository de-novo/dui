#!/usr/bin/env python3
"""Stage the neutral invalidation computation from the paired overlay.

The transcription is select_invalidation in
experiments/style-wrapper-round2/invalidation-paired/overlay.py, plus the pin's
collect_component and reverse_closure at 0234313be1325619abf88a34d38d9b38507963cc.
It reads two frozen source-model documents. It does not time a cohort or edit
product source.

The independent check rebuilds the three predicates (changed component, inherited
walk, shared importer) without reading the stage insertion log.
"""

import json
import sys
from pathlib import Path


BUTTON = "src/components/ui/button.tsx#Button"
FORBIDDEN = "src/features/errors/forbidden.tsx#ForbiddenError"
ROUTE_COMPONENT = "src/routes/_authenticated/errors/$error.tsx#RouteComponent"
EDITED_FILE = "src/features/errors/forbidden.tsx"

HISTORICAL_COMPONENTS = [
    BUTTON,
    FORBIDDEN,
    ROUTE_COMPONENT,
]
HISTORICAL_SCREENS = [
    "route:/",
    "route:/401",
    "route:/403",
    "route:/404",
    "route:/500",
    "route:/503",
    "route:/apps",
    "route:/chats",
    "route:/clerk/user-management",
    "route:/errors/forbidden",
    "route:/errors/internal-server-error",
    "route:/errors/maintenance-error",
    "route:/errors/not-found",
    "route:/errors/unauthorized",
    "route:/tasks",
    "route:/users",
]
HISTORICAL_BUTTON_SCREENS = [
    "route:/",
    "route:/401",
    "route:/404",
    "route:/500",
    "route:/503",
    "route:/apps",
    "route:/chats",
    "route:/clerk/user-management",
    "route:/tasks",
    "route:/users",
]


def walk_children(node):
    """Pin Node::children: branch arms, render functions, and createElement."""
    kind = node.get("kind")
    if kind in ("fragment", "element", "instance", "list", "renderFunction", "createElement"):
        return list(node.get("children") or [])
    if kind == "branch":
        children = []
        for arm in node.get("arms") or []:
            children.extend(arm.get("children") or [])
        return children
    return []


def collect_component(by_id, start):
    """Pin collect_component. The start id is recorded even when it has no body."""
    seen = []
    seen_set = set()

    def visit(component_id):
        if component_id in seen_set:
            return
        seen_set.add(component_id)
        seen.append(component_id)
        component = by_id.get(component_id)
        if component is None:
            return
        stack = [component["root"]]
        while stack:
            node = stack.pop()
            if node.get("kind") == "instance":
                visit(node.get("component"))
            stack.extend(walk_children(node))

    visit(start)
    return seen


def instance_path(by_id, start, target):
    """One component-id path from start to target along instance edges."""
    if start == target:
        return [{"component": start, "via": None}]
    parent = {start: None}
    via = {}
    queue = [start]
    seen = {start}
    while queue:
        current = queue.pop(0)
        component = by_id.get(current)
        if component is None:
            continue
        stack = [component["root"]]
        while stack:
            node = stack.pop()
            if node.get("kind") == "instance":
                nxt = node.get("component")
                if nxt not in seen:
                    seen.add(nxt)
                    parent[nxt] = current
                    via[nxt] = node.get("id")
                    queue.append(nxt)
                    if nxt == target:
                        path = []
                        cursor = target
                        while cursor is not None:
                            path.append({"component": cursor, "via": via.get(cursor)})
                            cursor = parent[cursor]
                        path.reverse()
                        return path
            stack.extend(walk_children(node))
    return None


def node_has_style(node):
    kind = node.get("kind")
    if kind == "element":
        if node.get("style") or node.get("unresolvedStyle"):
            return True
        return any(node_has_style(child) for child in (node.get("children") or []))
    if kind in ("fragment", "instance"):
        return any(node_has_style(child) for child in (node.get("children") or []))
    return False


def child_style_changed(left, right):
    if len(left) != len(right):
        return any(node_has_style(node) for node in left) or any(node_has_style(node) for node in right)
    return any(node_style_changed(before, after) for before, after in zip(left, right))


def node_style_changed(old, new):
    """Overlay node_style_changed. Branch arms are not style children."""
    if old.get("kind") != new.get("kind"):
        return False
    kind = old.get("kind")
    if kind == "element":
        return (
            (old.get("style") or []) != (new.get("style") or [])
            or (old.get("unresolvedStyle") or []) != (new.get("unresolvedStyle") or [])
            or child_style_changed(old.get("children") or [], new.get("children") or [])
        )
    if kind in ("fragment", "instance"):
        return child_style_changed(old.get("children") or [], new.get("children") or [])
    return False


def by_id(model):
    return {component["id"]: component for component in model.get("components") or []}


def files_by_path(model):
    return {item["path"]: item for item in model.get("files") or []}


def dependency_graph(model):
    return {item["path"]: list(item.get("imports") or []) for item in model.get("files") or []}


def changed_file_set(old, new, scan_changed):
    changed = set(scan_changed)
    old_files = files_by_path(old)
    new_files = files_by_path(new)
    for path, item in new_files.items():
        if old_files.get(path) != item:
            changed.add(path)
    for path in old_files:
        if path not in new_files:
            changed.add(path)
    return changed


def reverse_closure(old_graph, new_graph, changed):
    dependents = {}
    for graph in (old_graph, new_graph):
        for path, imports in graph.items():
            for imported in imports:
                dependents.setdefault(imported, set()).add(path)
    affected = set()
    pending = list(changed)
    while pending:
        path = pending.pop()
        if path in affected:
            continue
        affected.add(path)
        pending.extend(dependents.get(path, ()))
    return affected


def changed_component_ids(old, new):
    previous = by_id(old)
    current = by_id(new)
    changed = set()
    for component_id, component in current.items():
        if previous.get(component_id) != component:
            changed.add(component_id)
    for component_id in previous:
        if component_id not in current:
            changed.add(component_id)
    return changed


def inheritable_style_changed(old, new, ids):
    old_ids = by_id(old)
    new_ids = by_id(new)
    opened = []
    for component_id in sorted(ids):
        before = old_ids.get(component_id)
        after = new_ids.get(component_id)
        if before is None or after is None:
            continue
        if node_style_changed(before["root"], after["root"]):
            opened.append(component_id)
    return opened


def component_file(component):
    return component["location"]["file"]


def screens_hitting(model, component_ids):
    found = []
    current = by_id(model)
    for screen in model.get("screens") or []:
        closure = collect_component(current, screen["component"])
        if any(component_id in component_ids for component_id in closure):
            found.append(screen["id"])
    return found


def neutral_stages(old, new, scan_changed):
    """Replay the overlay's neutral branch and record the insert that adds each id."""
    changed = changed_file_set(old, new, scan_changed)
    style_global = any(path.endswith(".css") for path in changed)
    affected_files = reverse_closure(dependency_graph(old), dependency_graph(new), changed)
    if style_global:
        affected_files = set(affected_files)
        affected_files.update(item["path"] for item in new.get("files") or [])
    route_components = []
    for component in new.get("components") or []:
        if component_file(component) in affected_files:
            route_components.append(component["id"])
    if style_global:
        route_components = [component["id"] for component in new.get("components") or []]
    reason = "route-css-global" if style_global else "route-file-closure"
    direct = changed_component_ids(old, new)
    style_open = inheritable_style_changed(old, new, direct)
    inherited_inserts = []
    shared_inserts = []
    shared_already = []
    neutral = None
    replaced = False
    if style_global:
        reason = "neutral-opaque-stylesheet"
    elif not direct:
        reason = "neutral-opaque-unparsed"
    else:
        replaced = True
        neutral = set(direct)
        if style_open:
            current = by_id(new)
            for component_id in sorted(direct):
                for seen_id in collect_component(current, component_id):
                    if seen_id in neutral:
                        continue
                    neutral.add(seen_id)
                    inherited_inserts.append({"id": seen_id, "from": component_id})
            reason = "neutral-fact-and-inherited"
        else:
            reason = "neutral-changed-facts"
        shared = False
        for component in new.get("components") or []:
            file_path = component_file(component)
            if file_path in affected_files and file_path not in changed:
                component_id = component["id"]
                if component_id in neutral:
                    shared_already.append(component_id)
                else:
                    neutral.add(component_id)
                    shared_inserts.append(component_id)
                    shared = True
        if reason == "neutral-changed-facts" and shared:
            reason = "neutral-fact-and-shared"
    if replaced:
        final_components = set(neutral)
        final_files = sorted(
            {
                component_file(component)
                for component in new.get("components") or []
                if component["id"] in final_components
            }
        )
    else:
        final_components = set(route_components)
        final_files = sorted(affected_files)
    final_screens = screens_hitting(new, final_components)
    without_button = screens_hitting(new, final_components - {BUTTON})
    button_screens = sorted(set(final_screens) - set(without_button))
    current = by_id(new)
    button_component = current.get(BUTTON)
    button_file = component_file(button_component) if button_component else None
    inserted_by = "absent"
    inserting_from = None
    if BUTTON in direct and BUTTON in final_components:
        inserted_by = "changed-facts"
    else:
        inherited_hit = [row for row in inherited_inserts if row["id"] == BUTTON]
        if inherited_hit:
            inserted_by = "inherited-walk"
            inserting_from = inherited_hit[0]["from"]
        elif BUTTON in shared_inserts:
            inserted_by = "shared-importer"
    walk_contains = []
    if style_open:
        for component_id in sorted(direct):
            if BUTTON in collect_component(current, component_id) and BUTTON != component_id:
                walk_contains.append(component_id)
            elif BUTTON == component_id and BUTTON in direct:
                walk_contains.append(component_id)
    path = None
    if inserting_from and BUTTON in current:
        path = instance_path(current, inserting_from, BUTTON)
    elif BUTTON in direct:
        path = [{"component": BUTTON, "via": None}]
    screen_rows = []
    for screen in new.get("screens") or []:
        if screen["id"] not in button_screens:
            continue
        closure = set(collect_component(current, screen["component"]))
        screen_rows.append(
            {
                "id": screen["id"],
                "root": screen["component"],
                "hits": sorted(closure & final_components),
                "path": instance_path(current, screen["component"], BUTTON),
            }
        )
    return {
        "reason": reason,
        "replacedRouteSet": replaced,
        "changedFiles": sorted(changed),
        "styleGlobal": style_global,
        "reverseClosure": sorted(affected_files),
        "routeComponents": sorted(set(route_components)),
        "direct": sorted(direct),
        "styleGate": style_open,
        "inheritedInserts": inherited_inserts,
        "sharedInserts": shared_inserts,
        "sharedAlreadyPresent": shared_already,
        "components": sorted(final_components),
        "files": final_files,
        "screens": sorted(final_screens),
        "screensWithoutButton": sorted(without_button),
        "screensDependingOnButton": button_screens,
        "buttonScreens": screen_rows,
        "button": {
            "present": BUTTON in final_components,
            "file": button_file,
            "insertedBy": inserted_by,
            "from": inserting_from,
            "path": path,
            "inDirect": BUTTON in direct,
            "inheritedFrom": [row["from"] for row in inherited_inserts if row["id"] == BUTTON],
            "sharedInserted": BUTTON in shared_inserts,
            "sharedAlreadyPresent": BUTTON in shared_already,
            "fileInReverseClosure": button_file in affected_files if button_file else False,
            "fileIsChanged": button_file in changed if button_file else False,
            "walkContainsFrom": walk_contains,
        },
    }


def independent_attribution(old, new, scan_changed):
    """Predicates only. This does not read neutral_stages."""
    changed = changed_file_set(old, new, scan_changed)
    closure = reverse_closure(dependency_graph(old), dependency_graph(new), changed)
    direct = changed_component_ids(old, new)
    style_open = inheritable_style_changed(old, new, direct)
    current = by_id(new)
    button = current.get(BUTTON)
    button_file = component_file(button) if button else None
    inherited_from = []
    if style_open:
        for component_id in sorted(direct):
            seen = collect_component(current, component_id)
            if BUTTON in seen and BUTTON not in direct:
                inherited_from.append(component_id)
    shared = bool(
        button_file
        and button_file in closure
        and button_file not in changed
        and BUTTON not in direct
    )
    # Same final component set the overlay would publish, rebuilt from the predicates.
    if any(path.endswith(".css") for path in changed) or not direct:
        final = {
            component["id"]
            for component in new.get("components") or []
            if component_file(component) in closure or any(path.endswith(".css") for path in changed)
        }
        if any(path.endswith(".css") for path in changed):
            final = {component["id"] for component in new.get("components") or []}
    else:
        final = set(direct)
        if style_open:
            for component_id in direct:
                final.update(collect_component(current, component_id))
        for component in new.get("components") or []:
            file_path = component_file(component)
            if file_path in closure and file_path not in changed:
                final.add(component["id"])
    full_screens = set(screens_hitting(new, final))
    without = set(screens_hitting(new, final - {BUTTON}))
    pathways = []
    if BUTTON in direct:
        pathways.append("changed-facts")
    if inherited_from:
        pathways.append("inherited-walk")
    if shared and BUTTON not in direct:
        pathways.append("shared-importer")
    order = ["changed-facts", "inherited-walk", "shared-importer"]
    active = [name for name in order if name in pathways]
    return {
        "pathways": active,
        "insertedBy": active[0] if active else "absent",
        "inheritedFrom": inherited_from,
        "sharedCandidate": shared,
        "inDirect": BUTTON in direct,
        "styleGate": style_open,
        "screensDependingOnButton": sorted(full_screens - without),
        "components": sorted(final),
        "screens": sorted(full_screens),
    }


def compare_attributions(stages, independent):
    return {
        "insertedByAgrees": stages["button"]["insertedBy"] == independent["insertedBy"],
        "componentsAgree": stages["components"] == independent["components"],
        "screensAgree": stages["screens"] == independent["screens"],
        "buttonScreensAgree": stages["screensDependingOnButton"] == independent["screensDependingOnButton"],
        "pathwayCount": len(independent["pathways"]),
        "finalSetAloneDistinguishes": len(independent["pathways"]) <= 1,
        "pathways": independent["pathways"],
    }


def historical_agreement(stages):
    return {
        "components": stages["components"] == HISTORICAL_COMPONENTS,
        "screens": stages["screens"] == HISTORICAL_SCREENS,
        "buttonScreens": stages["screensDependingOnButton"] == HISTORICAL_BUTTON_SCREENS,
        "reason": stages["reason"] == "neutral-fact-and-inherited",
        "changedFiles": stages["changedFiles"] == [EDITED_FILE],
        "routeComponentsOmitButton": BUTTON not in stages["routeComponents"]
        and stages["routeComponents"] == [FORBIDDEN, ROUTE_COMPONENT],
    }


def report(old, new, scan_changed):
    stages = neutral_stages(old, new, scan_changed)
    independent = independent_attribution(old, new, scan_changed)
    return {
        "role": "invalidation-admin-button-cause",
        "edit": EDITED_FILE,
        "stages": stages,
        "independent": independent,
        "agreement": compare_attributions(stages, independent),
        "historical": historical_agreement(stages),
    }


def main():
    old = json.loads(Path(sys.argv[1]).read_text())
    new = json.loads(Path(sys.argv[2]).read_text())
    scan = sys.argv[3:] or [EDITED_FILE]
    json.dump(report(old, new, scan), sys.stdout, indent=2)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
