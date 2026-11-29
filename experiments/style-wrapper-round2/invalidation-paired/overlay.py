#!/usr/bin/env python3
"""Patch a disposable checkout of dui 0234313. Does not touch a donor worktree.

Three lanes share extract_current and the canvas renderer. DUI_INVALIDATION_LANE
selects which mounted cards the patch invalidates:

- full: every component and every screen
- route: the pinned file closure, with any CSS edit marked global
- neutral: components whose facts changed, plus inherited descendants when a
  style declaration changed and shared importers of the changed file. A CSS
  edit stays on the conservative global set because schema v1 does not name
  the consuming card.
"""

from pathlib import Path
import sys

HOT_OLD = """    let style_global = changed.iter().any(|path| path.ends_with(\".css\"));
    let mut affected_files = reverse_closure(&old_graph, &new_graph, &changed);
    if style_global {
        // Theme extraction and the ordinary stylesheet cascade are global in schema v1.
        // Any CSS edit therefore invalidates every card rather than hiding a stale style.
        affected_files.extend(new.files.iter().map(|file| file.path.clone()));
    }
    let mut affected_components: BTreeSet<String> = new
        .components
        .iter()
        .filter(|component| affected_files.contains(&component.location.file))
        .map(|component| component.id.clone())
        .collect();
    if style_global {
        affected_components.extend(new.components.iter().map(|component| component.id.clone()));
    }
"""

HOT_NEW = """    let (mut affected_files, mut affected_components) =
        select_invalidation(old, new, &old_graph, &new_graph, &changed);
"""

HELPERS = r'''
fn changed_component_ids(old: &SourceModel, new: &SourceModel) -> BTreeSet<String> {
    let previous: BTreeMap<_, _> = old
        .components
        .iter()
        .map(|component| (component.id.as_str(), component))
        .collect();
    let mut changed = BTreeSet::new();
    for component in &new.components {
        match previous.get(component.id.as_str()) {
            Some(before) if *before == component => {}
            _ => {
                changed.insert(component.id.clone());
            }
        }
    }
    for component in &old.components {
        if !new.components.iter().any(|candidate| candidate.id == component.id) {
            changed.insert(component.id.clone());
        }
    }
    changed
}

fn node_style_changed(old: &Node, new: &Node) -> bool {
    match (old, new) {
        (Node::Element(left), Node::Element(right)) => {
            left.style != right.style
                || left.unresolved_style != right.unresolved_style
                || child_style_changed(&left.children, &right.children)
        }
        (Node::Fragment(left), Node::Fragment(right)) => {
            child_style_changed(&left.children, &right.children)
        }
        (Node::Instance(left), Node::Instance(right)) => {
            child_style_changed(&left.children, &right.children)
        }
        _ => false,
    }
}

fn child_style_changed(left: &[Node], right: &[Node]) -> bool {
    if left.len() != right.len() {
        return left.iter().any(node_has_style) || right.iter().any(node_has_style);
    }
    left.iter()
        .zip(right.iter())
        .any(|(before, after)| node_style_changed(before, after))
}

fn node_has_style(node: &Node) -> bool {
    match node {
        Node::Element(element) => {
            !element.style.is_empty()
                || !element.unresolved_style.is_empty()
                || element.children.iter().any(node_has_style)
        }
        Node::Fragment(fragment) => fragment.children.iter().any(node_has_style),
        Node::Instance(instance) => instance.children.iter().any(node_has_style),
        _ => false,
    }
}

fn inheritable_style_changed(old: &SourceModel, new: &SourceModel, ids: &BTreeSet<String>) -> bool {
    ids.iter().any(|id| {
        old.component(id).zip(new.component(id)).is_some_and(|(before, after)| {
            node_style_changed(&before.root, &after.root)
        })
    })
}

fn select_invalidation(
    old: &SourceModel,
    new: &SourceModel,
    old_graph: &BTreeMap<String, Vec<String>>,
    new_graph: &BTreeMap<String, Vec<String>>,
    changed: &BTreeSet<String>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let lane = std::env::var("DUI_INVALIDATION_LANE").unwrap_or_else(|_| "route".to_string());
    let style_global = changed.iter().any(|path| path.ends_with(".css"));
    let mut affected_files = reverse_closure(old_graph, new_graph, changed);
    if style_global {
        affected_files.extend(new.files.iter().map(|file| file.path.clone()));
    }
    let mut affected_components: BTreeSet<String> = new
        .components
        .iter()
        .filter(|component| affected_files.contains(&component.location.file))
        .map(|component| component.id.clone())
        .collect();
    if style_global {
        affected_components.extend(new.components.iter().map(|component| component.id.clone()));
    }
    let mut reason = if style_global { "route-css-global" } else { "route-file-closure" };
    if lane == "full" {
        affected_files.extend(new.files.iter().map(|file| file.path.clone()));
        affected_components.extend(new.components.iter().map(|component| component.id.clone()));
        reason = "full-every-card";
    } else if lane == "neutral" {
        if style_global {
            reason = "neutral-opaque-stylesheet";
        } else {
            let direct = changed_component_ids(old, new);
            if direct.is_empty() {
                reason = "neutral-opaque-unparsed";
            } else {
                let mut neutral = direct.clone();
                if inheritable_style_changed(old, new, &direct) {
                    for id in &direct {
                        let mut seen = BTreeSet::new();
                        collect_component(new, id, &mut seen);
                        neutral.extend(seen);
                    }
                    reason = "neutral-fact-and-inherited";
                } else {
                    reason = "neutral-changed-facts";
                }
                let mut shared = false;
                for component in &new.components {
                    if affected_files.contains(&component.location.file)
                        && !changed.contains(&component.location.file)
                    {
                        shared = neutral.insert(component.id.clone()) || shared;
                    }
                }
                if reason == "neutral-changed-facts" && shared {
                    reason = "neutral-fact-and-shared";
                }
                affected_components = neutral;
                affected_files = new
                    .components
                    .iter()
                    .filter(|component| affected_components.contains(&component.id))
                    .map(|component| component.location.file.clone())
                    .collect();
            }
        }
    }
    let affected_screens: BTreeSet<String> = new
        .screens
        .iter()
        .filter(|screen| {
            let mut components = BTreeSet::new();
            collect_component(new, &screen.component, &mut components);
            components.iter().any(|id| affected_components.contains(id))
        })
        .map(|screen| screen.id.clone())
        .collect();
    eprintln!(
        "{}",
        json!({
            "kind": "invalidation-set",
            "lane": lane,
            "reason": reason,
            "affectedFiles": affected_files.iter().cloned().collect::<Vec<_>>(),
            "affectedComponents": affected_components.iter().cloned().collect::<Vec<_>>(),
            "affectedScreens": affected_screens.iter().cloned().collect::<Vec<_>>(),
        })
    );
    (affected_files, affected_components)
}

'''

PATCH_LANE = '''        "affectedScreens":affected_screens,
    });'''

PATCH_LANE_NEW = '''        "affectedScreens":affected_screens,
    });
    patch["invalidationLane"] = json!(std::env::var("DUI_INVALIDATION_LANE").unwrap_or_else(|_| "route".to_string()));'''

CLIENT_RETURN_OLD = '''  return {
    ...raw,
    files: patchEntities(raw.files as Raw[] | undefined, patch.files, "path"),
    screens: patchEntities(raw.screens as Raw[] | undefined, patch.screens, "id"),
    components: patchEntities(raw.components as Raw[] | undefined, patch.components, "id"),
    itemSchemas: patchEntities(raw.itemSchemas as Raw[] | undefined, patch.itemSchemas, "id"),
    tokens: patchEntities(raw.tokens as Raw[] | undefined, patch.tokens, "id"),
    edges: patchEntities(raw.edges as Raw[] | undefined, patch.edges, "id"),
    diagnostics: patch.diagnostics ?? raw.diagnostics,
  } as Model;
'''

CLIENT_RETURN_NEW = '''  const next = {
    ...raw,
    files: patchEntities(raw.files as Raw[] | undefined, patch.files, "path"),
    screens: patchEntities(raw.screens as Raw[] | undefined, patch.screens, "id"),
    components: patchEntities(raw.components as Raw[] | undefined, patch.components, "id"),
    itemSchemas: patchEntities(raw.itemSchemas as Raw[] | undefined, patch.itemSchemas, "id"),
    tokens: patchEntities(raw.tokens as Raw[] | undefined, patch.tokens, "id"),
    edges: patchEntities(raw.edges as Raw[] | undefined, patch.edges, "id"),
    diagnostics: patch.diagnostics ?? raw.diagnostics,
  } as Model;
  rememberInvalidation(next, patch);
  return next;
'''

CLIENT_HELPERS = '''
const stableTokens = new Map<string, object>();
const laneMode = new WeakMap<Model, string>();
const laneTokens = new WeakMap<Model, Map<string, object>>();

function rememberInvalidation(model: Model, patch: SourceModelPatch & { invalidationLane?: string }) {
  const lane = patch.invalidationLane ?? "route";
  laneMode.set(model, lane);
  if (lane === "full") return;
  const tokens = new Map<string, object>();
  for (const id of patch.affectedComponents ?? []) tokens.set(id, { id });
  laneTokens.set(model, tokens);
}

export function invalidationRenderKey(model: Model, root: string): object {
  if (laneMode.get(model) === "full") return model;
  const assigned = laneTokens.get(model)?.get(root);
  if (assigned) return assigned;
  let token = stableTokens.get(root);
  if (!token) {
    token = { root };
    stableTokens.set(root, token);
  }
  return token;
}
'''

FRAME_IMPORT_OLD = 'import type { SourceInputRenderContext } from "./sourceInputs";\n'
FRAME_IMPORT_NEW = '''import type { SourceInputRenderContext } from "./sourceInputs";
import { invalidationRenderKey } from "./hotReload";
'''

FRAME_MEMO_OLD = '''  const colorScheme = useViewerColorScheme();
  return useMemo(() => {
    if (!renderer || !model || !componentId) return undefined;
    try {
      return renderer.render(model, componentId, {
'''

FRAME_MEMO_NEW = '''  const colorScheme = useViewerColorScheme();
  const laneKey = model && componentId ? invalidationRenderKey(model, componentId) : model;
  return useMemo(() => {
    if (!renderer || !model || !componentId) return undefined;
    try {
      const counters = (globalThis as typeof globalThis & { __duiRendered?: string[] }).__duiRendered;
      counters?.push(componentId);
      return renderer.render(model, componentId, {
'''

FRAME_DEPS_OLD = "[renderer, model, componentId, width, height, colorScheme, assetUrl, input]"
FRAME_DEPS_NEW = "[renderer, laneKey, componentId, width, height, colorScheme, assetUrl, input]"

TYPE_OLD = "  affectedScreens?: string[];\n};"
TYPE_NEW = "  affectedScreens?: string[];\n  invalidationLane?: string;\n};"


def replace_once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    count = text.count(old)
    if count != 1:
        raise SystemExit(f"{path}: expected one match, found {count} for {old[:80]!r}")
    path.write_text(text.replace(old, new, 1))


def main() -> None:
    root = Path(sys.argv[1]).resolve()
    hot = root / "crates/dui/src/viewer/hot_reload.rs"
    client = root / "apps/canvas/src/features/model/hotReload.ts"
    frame = root / "apps/canvas/src/features/model/ApproximateModelFrame.tsx"
    replace_once(hot, HOT_OLD, HOT_NEW)
    replace_once(hot, "#[cfg(test)]", HELPERS + "#[cfg(test)]")
    replace_once(hot, PATCH_LANE, PATCH_LANE_NEW)
    replace_once(client, TYPE_OLD, TYPE_NEW)
    replace_once(client, CLIENT_RETURN_OLD, CLIENT_RETURN_NEW)
    client.write_text(client.read_text() + CLIENT_HELPERS)
    replace_once(frame, FRAME_IMPORT_OLD, FRAME_IMPORT_NEW)
    replace_once(frame, FRAME_MEMO_OLD, FRAME_MEMO_NEW)
    replace_once(frame, FRAME_DEPS_OLD, FRAME_DEPS_NEW)
    print(f"overlay applied {root}")


if __name__ == "__main__":
    main()
