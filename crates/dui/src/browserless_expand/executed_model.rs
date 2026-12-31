//! Owns building the source model whose component root is the executed tree.

use super::{
    added_elements::mark_added_elements,
    dialog,
    evidence_props::{DIALOG_MODAL_PROP, literal},
    node_conversion::NodeConverter,
    placed_files::PlacedFiles,
    shadow_conversion::convert_with_shadow_roots,
    shipped_identity::DocumentElements,
    static_evidence::{copy_static_document_evidence, static_document_evidence_map},
    time_diagnostics::{shown_moment_diagnostic, unfinished_time_diagnostic},
    verification::{
        LAYOUT_READ_UNKNOWN, LayoutReadTaint, RANDOM_VALUES_UNSEEDED, SCRIPT_ANIMATION_UNVERIFIED,
        SHADOW_ROOT_UNRESOLVED, layout_read_taint_message, non_finite_layout_answers,
        stamp_layout_read_taint,
    },
};
use dui_core::source_model::{self as sm, Node, SourceModel};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, path::Path};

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

fn normalize_runtime_locations(value: &mut Value, files: &mut PlacedFiles<'_>, depth: usize) {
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
                    .is_some_and(|file| files.holds(file));
                if !valid {
                    *location = json!({"file":"browserless-dom.json","line":1,"column":1,"start":0,"end":0});
                }
            }
            for child in object.values_mut() {
                normalize_runtime_locations(child, files, depth + 1);
            }
        }
        Value::Array(items) => {
            for child in items {
                normalize_runtime_locations(child, files, depth + 1);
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
    let files = PlacedFiles::new(project, &model.files);
    let mut converter = NodeConverter::new(execution, base_url, files);
    let is_fragment = static_document && matches!(selected.root, Node::Fragment(_));
    let is_whole_static_document = static_document && !is_fragment;
    let mut root = if is_fragment {
        executed_body(&selected.root, tree, &mut converter)?
    } else {
        convert_with_shadow_roots(tree, &mut converter, false)?
            .ok_or_else(|| "execution output tree is not an element".to_owned())?
    };
    let mut files = converter.into_files();
    normalize_runtime_locations(&mut root, &mut files, 0);
    let layout_gaps = LayoutGaps::of(execution);
    if layout_gaps.any() {
        stamp_layout_read_taint(&mut root);
    }
    if is_whole_static_document {
        copy_shipped_evidence(&mut root, &selected.root, execution)?;
    }
    // Hash the same wire representation as before decoding the untrusted root.
    // Other screens and the compiled cascade never need a JSON round trip.
    let execution_bytes = serde_json::to_vec(&root).map_err(|error| error.to_string())?;
    if dialog_binding.is_some() {
        mark_modal_dialog(&mut root);
    }
    let root = serde_json::from_value(root)
        .map_err(|error| format!("executed DOM does not form a valid schema-v1 model: {error}"))?;
    let mut converted = model.with_component_root(selected, root);
    if dialog_binding.is_some() {
        converted.diagnostics.push(sm::Diagnostic {
            code: "dialog-presentation-unverified".into(),
            message: "The source button opened the dialog. Top-layer compositing and background inertness are unverified.".into(),
            location: Some(selected.location.clone()),
        });
    }
    converted.files.extend(files.added());
    converted.files.sort_by(|a, b| a.path.cmp(&b.path));
    append_file_if_missing(&mut converted.files, &execution_bytes);
    dui_expand::select_page_styles(&mut converted, &selected.id).map_err(|e| e.to_string())?;
    if is_whole_static_document && every_shipped_sheet_is_disabled(execution) {
        drop_disabled_sheet_evidence(&mut converted, component);
    }
    let diagnostics = [
        unresolved_shadow_diagnostic(&converted, component),
        Some(sm::Diagnostic {
            code: "browserless-execution".to_owned(),
            message: "Component root replaced by the settled browserless DOM; per-element data-dui-provenance attributes carry source-map/component-marker confidence.".to_owned(),
            location: None,
        }),
        unfinished_time_diagnostic(execution),
        shown_moment_diagnostic(execution),
        layout_gaps.any().then(|| layout_gaps.diagnostic(execution)),
        script_animation_diagnostic(execution),
        unseeded_values_diagnostic(execution),
        not_supported_diagnostic(execution),
    ];
    converted
        .diagnostics
        .extend(diagnostics.into_iter().flatten());
    Ok(converted)
}

/// The mapped activation is proven only when the dialog opened as a modal one.
fn mark_modal_dialog(root: &mut Value) {
    if root["tag"] == "dialog"
        && let Some(props) = root.get_mut("props").and_then(Value::as_object_mut)
    {
        props.insert(
            DIALOG_MODAL_PROP.into(),
            literal(Value::String("true".into())),
        );
    }
}

/// The executed body in the place of a source that names only its contents. The body itself
/// keeps its classes and styles: it may lay out its children, such as a column with the last
/// one at the bottom. Without a body the source's fragment stays, empty.
fn executed_body(
    fragment: &Node,
    tree: &Value,
    converter: &mut NodeConverter<'_>,
) -> Result<Value, String> {
    let tag = |node: &Value| node.get("tag").and_then(Value::as_str).map(str::to_owned);
    let body = child_nodes(Some(tree)).find(|child| tag(child).as_deref() == Some("body"));
    if let Some(mut body) = body.cloned() {
        if let Some(children) = body.get_mut("children").and_then(Value::as_array_mut) {
            children.retain(|child| !matches!(tag(child).as_deref(), Some("script" | "template")));
        }
        if let Some(body) = convert_with_shadow_roots(&body, converter, false)? {
            return Ok(body);
        }
    }
    let mut fragment = serde_json::to_value(fragment).map_err(|error| error.to_string())?;
    fragment["children"] = Value::Array(Vec::new());
    Ok(fragment)
}

fn child_nodes(node: Option<&Value>) -> impl Iterator<Item = &Value> {
    node.and_then(|node| node.get("children"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn copy_shipped_evidence(
    root: &mut Value,
    shipped_root: &Node,
    execution: &Value,
) -> Result<(), String> {
    let original = serde_json::to_value(shipped_root).map_err(|error| error.to_string())?;
    let evidence = static_document_evidence_map(&original);
    let elements = DocumentElements::of(execution)?;
    let paths = &elements.shipped;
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
    copy_static_document_evidence(root, &evidence, paths, stable_context);
    mark_added_elements(root, &evidence, &elements.added);
    Ok(())
}

/// A proven static document can deliberately disable every sheet. The empty runtime cascade then
/// accounts for the style facts observed at map time. Incomplete documents and unreadable or
/// missing sheets stay conservative.
fn every_shipped_sheet_is_disabled(execution: &Value) -> bool {
    execution["stylesheets"].as_array().is_some_and(|sheets| {
        !sheets.is_empty()
            && sheets.iter().all(|sheet| {
                sheet["initial"] == true
                    && sheet["disabled"] == true
                    && sheet["status"] == "readable"
            })
    })
}

fn drop_disabled_sheet_evidence(model: &mut SourceModel, component: &str) {
    let Some(document) = &mut model.document_style else {
        return;
    };
    for evidence in &mut document.style_evidence {
        if model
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

fn unresolved_shadow_diagnostic(model: &SourceModel, component: &str) -> Option<sm::Diagnostic> {
    let count = unresolved_shadow_hosts(
        model
            .components
            .iter()
            .find(|entry| entry.id == component)
            .map(|entry| &entry.root)
            .expect("selected component remains in the converted model"),
    );
    (count > 0).then(|| sm::Diagnostic {
        code: SHADOW_ROOT_UNRESOLVED.to_owned(),
        message: format!("The executed document contains {count} shadow host(s) whose content or scoped style evidence is outside the exact default-slot, empty-live-region, or empty-sheetless-tree proofs. Their light children are not credited as rendered content, generated shadow content is not attributed to a source box, and the screen is unverified ({SHADOW_ROOT_UNRESOLVED})."),
        location: None,
    })
}

fn script_animation_diagnostic(execution: &Value) -> Option<sm::Diagnostic> {
    let count = execution["scriptAnimationCount"]
        .as_u64()
        .filter(|count| *count > 0)?;
    Some(sm::Diagnostic {
        code: SCRIPT_ANIMATION_UNVERIFIED.to_owned(),
        message: format!(
            "The executor tracked {count} script animation(s) with limited keyframe interpolation. Intermediate reads and their effects are unverified. No row of this screen is compared."
        ),
        location: None,
    })
}

/// What the page used and dui does not have. A page that only asks for it is not listed.
fn not_supported_diagnostic(execution: &Value) -> Option<sm::Diagnostic> {
    let texts = |list: &Value| {
        let items = list.as_array().into_iter().flatten();
        items.filter_map(Value::as_str).map(str::to_owned).collect()
    };
    let mut used: Vec<String> = texts(&execution["usedMissingApis"]);
    let canvases = execution["canvases"].as_array().into_iter().flatten();
    for canvas in canvases.filter(|canvas| canvas["connected"] == true) {
        let kinds = texts(&canvas["unsupportedContextRequests"]);
        used.extend(
            kinds
                .into_iter()
                .map(|kind| format!("canvas drawing ({kind})")),
        );
    }
    used.sort();
    used.dedup();
    (!used.is_empty()).then(|| sm::Diagnostic {
        code: sm::NOT_SUPPORTED.to_owned(),
        message: format!("Not supported here: {}", used.join(", ")),
        location: None,
    })
}

fn unseeded_values_diagnostic(execution: &Value) -> Option<sm::Diagnostic> {
    let operations: Vec<&str> = execution
        .pointer("/determinism/unseeded")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    (!operations.is_empty()).then(|| sm::Diagnostic {
        code: RANDOM_VALUES_UNSEEDED.to_owned(),
        message: format!(
            "The application used random values that no seed reaches ({}). Another run can draw another screen, so this one is unverified. No row of it is compared.",
            operations.join(", ")
        ),
        location: None,
    })
}

/// Layout facts the run asked for and could not get, so later script decisions are unknown.
struct LayoutGaps {
    non_finite_answers: Option<LayoutReadTaint>,
    unresolved_scrolls: u64,
    pending_resizes: u64,
    /// Recorded offsets alone cannot prove that a renderer reproduced the same scroll geometry or
    /// the same visible portion of the container.
    element_scroll_moved: bool,
}

impl LayoutGaps {
    fn of(execution: &Value) -> Self {
        let reads = &execution["measurementReads"];
        Self {
            non_finite_answers: non_finite_layout_answers(execution),
            unresolved_scrolls: reads["unresolvedScrolls"].as_u64().unwrap_or(0),
            pending_resizes: reads["pendingResizes"].as_u64().unwrap_or(0),
            element_scroll_moved: reads["elementScrollMoved"].as_bool().unwrap_or(false),
        }
    }

    fn any(&self) -> bool {
        self.non_finite_answers.is_some()
            || self.unresolved_scrolls > 0
            || self.pending_resizes > 0
            || self.element_scroll_moved
    }

    fn diagnostic(&self, execution: &Value) -> sm::Diagnostic {
        let mut sentences = Vec::new();
        sentences.extend(
            self.non_finite_answers
                .as_ref()
                .map(layout_read_taint_message),
        );
        if self.pending_resizes > 0 {
            sentences.push(format!("The layout bridge withheld {} ResizeObserver notification(s) without proven sizes. The screen is unverified and excluded from comparison.", self.pending_resizes));
        }
        if self.unresolved_scrolls > 0 {
            sentences.push(format!("The layout bridge could not resolve {} {} request(s). Their effects on later reads and event handlers are unknown. The screen is unverified and excluded from comparison.", self.unresolved_scrolls, unresolved_scroll_methods(execution)));
        }
        if self.element_scroll_moved {
            sentences.push("Element scrolling changed the viewport inside a container. The rendered scroll position is unverified and the screen is excluded from comparison.".to_owned());
        }
        sm::Diagnostic {
            code: LAYOUT_READ_UNKNOWN.to_owned(),
            message: sentences.join(" "),
            location: None,
        }
    }
}

fn unresolved_scroll_methods(execution: &Value) -> String {
    let methods = execution["measurementReads"]["reads"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|read| read["status"] == "unknown")
        .filter_map(|read| read["api"].as_str())
        .filter(|api| matches!(*api, "scrollIntoView" | "scrollTo" | "scroll" | "scrollBy"))
        .collect::<BTreeSet<_>>();
    if methods.is_empty() {
        "element scroll".to_owned()
    } else {
        methods.into_iter().collect::<Vec<_>>().join(", ")
    }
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
    fn what_a_page_used_and_dui_does_not_have_is_said_once() {
        let canvas =
            |connected| json!({"connected": connected, "unsupportedContextRequests": ["webgl"]});
        let execution = json!({
            "missingBrowserApis": ["RTCPeerConnection"],
            "usedMissingApis": ["Notification"],
            "canvases": [canvas(true), canvas(true), canvas(false)],
        });
        let said = super::not_supported_diagnostic(&execution).expect("a note");
        assert_eq!(said.code, sm::NOT_SUPPORTED);
        assert_eq!(
            said.message,
            "Not supported here: Notification, canvas drawing (webgl)"
        );
        // Asking for an API, and a canvas that is not on the page, need no words.
        let asked =
            json!({"missingBrowserApis": ["RTCPeerConnection"], "canvases": [canvas(false)]});
        assert!(super::not_supported_diagnostic(&asked).is_none());
    }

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
        let Node::Element(root) = &converted.components[0].root else {
            panic!("expected the executed body")
        };
        assert_eq!(root.tag, "body");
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
