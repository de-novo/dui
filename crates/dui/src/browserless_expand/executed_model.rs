//! Owns building the source model whose component root is the executed tree.

use super::{
    dialog,
    document_proof::has_runtime_additions,
    evidence_props::{execution_canvas_evidence, execution_image_evidence},
    node_conversion::convert_node,
    shadow_conversion::{ShadowConvertCtx, attach_shadow_roots},
    shipped_identity::shipped_paths,
    static_evidence::{copy_static_document_evidence, static_document_evidence_map},
    verification::{
        LAYOUT_READ_UNKNOWN, SCRIPT_ANIMATION_UNVERIFIED, SHADOW_ROOT_UNRESOLVED,
        TIMER_DRAIN_INCOMPLETE, layout_read_taint_message, never_settled_time_dependent,
        never_settled_time_dependent_diagnostic, non_finite_layout_answers,
        stamp_layout_read_taint,
    },
};
use dui_core::source_model::{self as sm, Node, SourceModel};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

fn append_file_if_missing(files: &mut Vec<sm::SourceFile>, execution_bytes: &[u8]) {
    const PATH: &str = "browserless-dom.json";
    if files.iter().any(|file| file.path == PATH) {
        return;
    }
    let index = files
        .iter()
        .position(|file| file.path.as_str() > PATH)
        .unwrap_or(files.len());
    files.insert(
        index,
        sm::SourceFile {
            path: PATH.to_owned(),
            language: sm::Language::Html,
            sha256: format!("{:x}", Sha256::digest(execution_bytes)),
            imports: Vec::new(),
        },
    );
}

fn normalize_runtime_locations(
    value: &mut Value,
    model_files: &std::collections::BTreeSet<&str>,
    depth: usize,
) {
    if depth > 96 {
        return;
    }
    match value {
        Value::Object(object) => {
            if let Some(location) = object.get_mut("location")
                && let Some(location_object) = location.as_object_mut()
            {
                let valid = location_object
                    .get("file")
                    .and_then(Value::as_str)
                    .is_some_and(|file| model_files.contains(file));
                if !valid {
                    *location = json!({"file":"browserless-dom.json","line":1,"column":1,"start":0,"end":0});
                }
            }
            for child in object.values_mut() {
                normalize_runtime_locations(child, model_files, depth + 1);
            }
        }
        Value::Array(items) => {
            for child in items {
                normalize_runtime_locations(child, model_files, depth + 1);
            }
        }
        _ => {}
    }
}

fn unresolved_shadow_hosts(node: &Node) -> usize {
    let mut count = 0;
    if let Node::Element(element) = node {
        count += usize::from(element.shadow_tree_is_unresolved());
        if let Some(shadow_root) = &element.shadow_root
            && let Some(children) = &shadow_root.children
        {
            count += children.iter().map(unresolved_shadow_hosts).sum::<usize>();
        }
    }
    count
        + node
            .children()
            .into_iter()
            .map(unresolved_shadow_hosts)
            .sum::<usize>()
}

pub(super) fn model_with_executed_root(
    model: &SourceModel,
    component: &str,
    execution: &Value,
    project: Option<&Path>,
    base_url: &str,
    static_document: bool,
) -> Result<SourceModel, String> {
    let tree = execution
        .get("tree")
        .ok_or_else(|| "execution output has no settled DOM tree".to_owned())?;
    let selected = model
        .components
        .iter()
        .find(|entry| entry.id == component)
        .ok_or_else(|| format!("component {component} does not exist in the source model"))?;
    let dialog_binding = dialog::binding(model, component);
    let tree = if let Some(binding) = &dialog_binding {
        dialog::settled(execution, binding).ok_or("missing settled dialog")?
    } else {
        tree
    };
    let fragment_static_root = static_document && matches!(selected.root, Node::Fragment(_));
    let mut next_id = 0u64;
    let images = execution_image_evidence(execution);
    let canvases = execution_canvas_evidence(execution);
    let model_files: std::collections::BTreeSet<&str> =
        model.files.iter().map(|file| file.path.as_str()).collect();
    let mut root = if fragment_static_root {
        let mut fragment =
            serde_json::to_value(&selected.root).map_err(|error| error.to_string())?;
        let body = tree
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|child| child.get("tag").and_then(Value::as_str) == Some("body"));
        let mut children = Vec::new();
        for child in body
            .and_then(|body| body.get("children"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|child| {
                !matches!(
                    child.get("tag").and_then(Value::as_str),
                    Some("script" | "template")
                )
            })
        {
            if let Some(mut converted) = convert_node(
                child,
                &mut next_id,
                project,
                base_url,
                &images,
                &canvases,
                &model_files,
            ) {
                attach_shadow_roots(
                    child,
                    &mut converted,
                    &mut next_id,
                    &ShadowConvertCtx {
                        project,
                        base_url,
                        images: &images,
                        canvases: &canvases,
                        model_files: &model_files,
                    },
                    false,
                )?;
                children.push(converted);
            }
        }
        fragment["children"] = Value::Array(children);
        fragment
    } else {
        let mut converted = convert_node(
            tree,
            &mut next_id,
            project,
            base_url,
            &images,
            &canvases,
            &model_files,
        )
        .ok_or_else(|| "execution output tree is not an element".to_owned())?;
        attach_shadow_roots(
            tree,
            &mut converted,
            &mut next_id,
            &ShadowConvertCtx {
                project,
                base_url,
                images: &images,
                canvases: &canvases,
                model_files: &model_files,
            },
            false,
        )?;
        converted
    };
    normalize_runtime_locations(&mut root, &model_files, 0);
    let layout_taint = non_finite_layout_answers(execution);
    let unresolved_scrolls = execution
        .pointer("/measurementReads/unresolvedScrolls")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let pending_resizes = execution
        .pointer("/measurementReads/pendingResizes")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    // Recorded offsets alone cannot prove that a renderer reproduced the same
    // scroll geometry or the same visible portion of the container.
    let element_scroll_moved = execution
        .pointer("/measurementReads/elementScrollMoved")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let unverified = layout_taint.is_some()
        || unresolved_scrolls > 0
        || pending_resizes > 0
        || element_scroll_moved;
    if unverified {
        stamp_layout_read_taint(&mut root);
    }
    if static_document && !fragment_static_root {
        let original = serde_json::to_value(&selected.root).map_err(|error| error.to_string())?;
        let evidence = static_document_evidence_map(&original);
        let (paths, _) = shipped_paths(execution)?;
        // Sibling order, ancestry and attribute selectors can affect nodes
        // other than the mutation target. Let expansion match the live tree.
        let stable_context = [
            "childListMutationCount",
            "attributeMutationCount",
            "characterDataMutationCount",
        ]
        .iter()
        .all(|key| execution["documentScripts"][key].as_u64() == Some(0))
            && paths.iter().all(|(current, original)| current == original)
            && execution["stylesheets"].as_array().is_some_and(|sheets| {
                sheets.iter().all(|sheet| {
                    matches!(sheet["kind"].as_str(), Some("style" | "link"))
                        && sheet["initial"] == true
                        && sheet["runtimeModified"] == false
                        && sheet["disabled"] == false
                        && sheet["status"] == "readable"
                })
            });
        copy_static_document_evidence(&mut root, &evidence, &paths, stable_context);
    }
    // Hash the same wire representation as before decoding the untrusted root.
    // Other screens and the compiled cascade never need a JSON round trip.
    let execution_bytes = serde_json::to_vec(&root).map_err(|error| error.to_string())?;
    let root = serde_json::from_value(root)
        .map_err(|error| format!("executed DOM does not form a valid schema-v1 model: {error}"))?;
    let mut converted = model.with_component_root(selected, root);
    if dialog_binding.is_some() {
        converted.diagnostics.push(sm::Diagnostic{code:"dialog-presentation-unverified".into(), message:"The source button opened the dialog. Top-layer compositing and background inertness are unverified.".into(), location:Some(selected.location.clone())});
    }
    append_file_if_missing(&mut converted.files, &execution_bytes);
    dui_expand::select_page_styles(&mut converted, &selected.id).map_err(|e| e.to_string())?;
    // A proven static document can deliberately disable every sheet. The
    // empty runtime cascade then accounts for those map-time observations.
    // Keep incomplete documents and unreadable or missing sheets conservative.
    if static_document
        && !fragment_static_root
        && execution["stylesheets"].as_array().is_some_and(|sheets| {
            !sheets.is_empty()
                && sheets.iter().all(|sheet| {
                    sheet["initial"] == true
                        && sheet["disabled"] == true
                        && sheet["status"] == "readable"
                })
        })
        && let Some(document) = &mut converted.document_style
    {
        for evidence in &mut document.style_evidence {
            if converted
                .screens
                .iter()
                .any(|screen| screen.component == component && screen.id == evidence.screen)
            {
                evidence.observed.retain(|kind| {
                    matches!(
                        kind,
                        sm::StyleEvidenceKind::IncompleteDocument
                            | sm::StyleEvidenceKind::StyleAttribute
                    )
                });
            }
        }
    }
    if static_document
        && execution["documentScripts"]
            .as_object()
            .is_some_and(has_runtime_additions)
    {
        converted.diagnostics.push(sm::Diagnostic {
            code:"runtime-only-document-elements".into(),
            message:"Generated document elements have no shipped source. Their visual effects are unverified.".into(),
            location:None,
        });
    }
    let unresolved_shadow_count = unresolved_shadow_hosts(
        converted
            .components
            .iter()
            .find(|entry| entry.id == component)
            .map(|entry| &entry.root)
            .expect("selected component remains in the converted model"),
    );
    if unresolved_shadow_count > 0 {
        converted.diagnostics.push(sm::Diagnostic {
            code: SHADOW_ROOT_UNRESOLVED.to_owned(),
            message: format!("The executed document contains {unresolved_shadow_count} shadow host(s) whose content or scoped style evidence is outside the exact default-slot, empty-live-region, or empty-sheetless-tree proofs. Their light children are not credited as rendered content, generated shadow content is not attributed to a source box, and the screen is unverified ({SHADOW_ROOT_UNRESOLVED})."),
            location: None,
        });
    }
    converted.diagnostics.push(sm::Diagnostic {
        code: "browserless-execution".to_owned(),
        message: "Component root replaced by the settled browserless DOM; per-element data-dui-provenance attributes carry source-map/component-marker confidence.".to_owned(),
        location: None,
    });
    if never_settled_time_dependent(execution) {
        converted
            .diagnostics
            .push(never_settled_time_dependent_diagnostic(execution));
    } else if execution["settled"] == true
        && execution["timeStates"]["selection"].is_null()
        && let Some(due) = execution["timeStates"]["unfinishedFromMs"].as_u64()
    {
        let pending = execution["settle"]["pendingTimers"].as_u64().unwrap_or(0);
        converted.diagnostics.push(sm::Diagnostic {
            code: TIMER_DRAIN_INCOMPLETE.into(),
            location: None,
            message: format!("A drain bound stopped execution with {pending} virtual task(s) pending, the earliest due at {due} ms inside the time-state horizon. The combined document is drawn but may lack their effects, so the whole screen is unverified ({TIMER_DRAIN_INCOMPLETE}). Only completed deadlines are offered or selectable."),
        });
    }
    if unverified {
        let mut message = layout_taint
            .as_ref()
            .map(layout_read_taint_message)
            .unwrap_or_default();
        if pending_resizes > 0 {
            if !message.is_empty() {
                message.push(' ');
            }
            message.push_str(&format!("The layout bridge withheld {pending_resizes} ResizeObserver notification(s) without proven sizes. The screen is unverified and excluded from comparison."));
        }
        if unresolved_scrolls > 0 {
            if !message.is_empty() {
                message.push(' ');
            }
            let methods = execution
                .pointer("/measurementReads/reads")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|read| read["status"] == "unknown")
                .filter_map(|read| read["api"].as_str())
                .filter(|api| matches!(*api, "scrollIntoView" | "scrollTo" | "scroll" | "scrollBy"))
                .collect::<std::collections::BTreeSet<_>>();
            let kind = if methods.is_empty() {
                "element scroll".to_owned()
            } else {
                methods.into_iter().collect::<Vec<_>>().join(", ")
            };
            message.push_str(&format!("The layout bridge could not resolve {unresolved_scrolls} {kind} request(s). Their effects on later reads and event handlers are unknown. The screen is unverified and excluded from comparison."));
        }
        if element_scroll_moved {
            if !message.is_empty() {
                message.push(' ');
            }
            message.push_str("Element scrolling changed the viewport inside a container. The rendered scroll position is unverified and the screen is excluded from comparison.");
        }
        converted.diagnostics.push(sm::Diagnostic {
            code: LAYOUT_READ_UNKNOWN.to_owned(),
            message,
            location: None,
        });
    }
    if let Some(count) = execution["scriptAnimationCount"]
        .as_u64()
        .filter(|n| *n > 0)
    {
        converted.diagnostics.push(sm::Diagnostic {
            code: SCRIPT_ANIMATION_UNVERIFIED.to_owned(),
            message: format!("The executor tracked {count} script animation(s) without interpolating keyframes. Intermediate reads and their effects are unverified. No row of this screen is compared."),
            location: None,
        });
    }
    Ok(converted)
}

#[cfg(test)]
mod tests {
    use super::{append_file_if_missing, model_with_executed_root};
    use crate::browserless_expand::{
        test_support::screens_model,
        verification::{LAYOUT_READ_UNKNOWN, NEVER_SETTLED_TIME_DEPENDENT},
    };
    use dui_core::source_model::{self as sm, Node};
    use serde_json::json;

    #[test]
    fn executed_projection_keeps_only_selected_tree_and_preserves_source_facts() {
        let mut model = screens_model(&[("/", "home"), ("/detail", "detail")]);
        let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
        for id in ["home", "detail"] {
            model.components.push(serde_json::from_value(json!({
                "id":id, "name":format!("Page {id}"), "location":location,
                "root":{"kind":"fragment","id":format!("root-{id}"),"location":location,"children":[]}
            })).expect("fixture component"));
        }
        for path in ["a.ts", "src/app.ts"] {
            model.files.push(sm::SourceFile {
                path: path.to_owned(),
                language: sm::Language::Html,
                sha256: "1".repeat(64),
                imports: Vec::new(),
            });
        }
        model.diagnostics.push(sm::Diagnostic {
            code: "existing".into(),
            message: "preserve".into(),
            location: None,
        });
        let execution = json!({
            "tree":{"kind":"element","tag":"html","children":[{"kind":"element","tag":"body","children":[
                {"kind":"text","value":"detail text"},{"kind":"element","tag":"script"}
            ]}]}, "settled":false, "completedWithoutFatalError":true, "settle":{"pendingTimers":2},
            "measurementReads":{"pendingResizes":1}
        });
        let converted = model_with_executed_root(
            &model,
            "detail",
            &execution,
            None,
            "https://example.test/",
            true,
        )
        .expect("executed projection");
        assert_eq!(converted.screens, model.screens);
        assert_eq!(converted.components.len(), 1);
        assert_eq!(converted.components[0].name, "Page detail");
        let Node::Fragment(root) = &converted.components[0].root else {
            panic!("expected static fragment")
        };
        assert_eq!(root.id, "root-detail");
        assert_eq!(root.children.len(), 1);
        assert!(matches!(root.children[0], Node::Text(_)));
        assert_eq!(
            converted
                .files
                .iter()
                .map(|file| file.path.as_str())
                .collect::<Vec<_>>(),
            ["a.ts", "browserless-dom.json", "src/app.ts"]
        );
        assert_eq!(
            converted
                .diagnostics
                .iter()
                .map(|d| d.code.as_str())
                .collect::<Vec<_>>(),
            [
                "existing",
                "browserless-execution",
                NEVER_SETTLED_TIME_DEPENDENT,
                LAYOUT_READ_UNKNOWN
            ]
        );
        let mut files = converted.files.clone();
        append_file_if_missing(&mut files, b"another tree");
        assert_eq!(files, converted.files);
        assert_eq!(model.components.len(), 2);
        assert_eq!(model.files.len(), 2);
        assert_eq!(model.diagnostics.len(), 1);
    }
}
