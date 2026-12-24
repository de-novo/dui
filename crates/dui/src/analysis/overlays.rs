//! Presents dialogs that were opened during a capture as screens of their own.

use super::locales::Languages;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// A capture that opened a compiler-found dialog becomes that screen's overlay node
/// (`<path>#overlay:<slug>`), like a dialog found by clicking, with its source location.
pub(super) fn present_fact_overlay(
    cell: &mut Value,
    row: &BTreeMap<String, Value>,
    overlay_facts: &BTreeMap<String, &Value>,
) {
    let Some(open) = cell["observation"]["forcedOverlay"]
        .as_object()
        .filter(|o| o["slug"].is_string())
        .cloned()
    else {
        return;
    };
    let Some(parent) = cell["path"].as_str().map(str::to_owned) else {
        return;
    };
    let slug = open["slug"].as_str().unwrap_or("dialog");
    let source: Vec<Value> = row
        .keys()
        .filter_map(|id| overlay_facts.get(id))
        .map(|f| json!({"file": f["file"], "line": f["line"], "element": f["label"]}))
        .collect();
    cell["path"] = json!(format!("{parent}#overlay:{slug}"));
    cell["overlay"] = json!({
        "kind": "dialog",
        "parentPath": parent,
        "slug": slug,
        "title": open["title"],
        "triggerLabel": open["title"],
        "scope": "main",
        "method": "compiler",
        "source": source,
    });
}

/// Promotes the modals, dialogs and drawers a capture found by clicking into verified child
/// screens (`<parentPath>#overlay:<slug>`). Routes that share a header share its overlays: those
/// appear once per slug, width and locale binding.
pub(super) fn clicked_overlay_cells(cells: &[Value], languages: &Languages<'_>) -> Vec<Value> {
    let mut promoted = Vec::new();
    let mut seen_paths = BTreeSet::new();
    let mut seen_in_header = BTreeSet::new();
    for cell in cells {
        let (Some(parent_path), Some(width), Some(overlays)) = (
            cell["path"].as_str(),
            cell["width"].as_u64(),
            cell["observation"]["overlays"].as_array(),
        ) else {
            continue;
        };
        let locale = languages
            .bound(parent_path)
            .and_then(|_| cell["locale"].as_str());
        for overlay in overlays {
            let (Some(slug), Some(image)) = (overlay["slug"].as_str(), overlay["image"].as_str())
            else {
                continue;
            };
            let header_key = (slug, width, locale);
            if overlay["scope"] == "header" {
                if !seen_in_header.insert(header_key) {
                    continue;
                }
            } else if seen_in_header.contains(&header_key) {
                continue;
            }
            let path = format!("{parent_path}#overlay:{slug}");
            if !seen_paths.insert((path.clone(), width)) {
                continue;
            }
            let mut screen = overlay_screen(parent_path, &path, width, slug, image, overlay);
            if let Some(locale) = locale {
                screen["locale"] = json!(locale);
            }
            promoted.push(screen);
        }
    }
    promoted
}

fn overlay_screen(
    parent_path: &str,
    path: &str,
    width: u64,
    slug: &str,
    image: &str,
    overlay: &Value,
) -> Value {
    let title = overlay["title"].as_str().unwrap_or(slug);
    let mut observation = json!({
        "ready": true,
        "settled": true,
        "width": width,
        "path": path,
    });
    if let Some(tree) = overlay.get("renderTree").filter(|t| t.is_array()) {
        observation["renderTree"] = tree.clone();
    }
    if let Some(dismissal) = overlay.get("dismissal").filter(|d| d.is_object()) {
        observation["dismissal"] = dismissal.clone();
    }
    let parent_slug: String = parent_path
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect();
    let state = format!("overlay-{parent_slug}-{slug}");
    json!({
        "scenario": state,
        "path": path,
        "width": width,
        "input": {},
        "state": state,
        "planIndex": 0,
        "status": "verified",
        "image": image,
        "overlay": {
            "kind": "dialog",
            "parentPath": parent_path,
            "slug": slug,
            "title": title,
            "triggerLabel": overlay["triggerLabel"].as_str().unwrap_or(title),
            "scope": overlay["scope"].as_str().unwrap_or("main"),
        },
        "observation": observation,
    })
}
