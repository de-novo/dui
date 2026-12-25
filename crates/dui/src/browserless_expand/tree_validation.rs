//! Owns the decision whether an executed tree may replace the mapped component root.

use super::{
    asset_prefix::valid_asset_prefix,
    component_proof::{
        MountProofTarget, conflicting_component_marker, entry_mount_proof,
        execution_tree_has_root_proof, intrinsic_dom_tag, location_end_line,
    },
    dialog,
    document_proof::{
        document_root_proof, execution_completed_without_fatal_error, is_served,
        static_document_root_proof, validate_static_document_execution,
    },
    routes::{bound_screens_for_url, settled_route_from_execution, settled_url_matches_route},
    shadow_evidence::validate_shadow_boundaries,
};
use dui_core::source_model::{Node, SourceModel};
use serde_json::{Value, json};
use std::path::Path;

pub(super) struct ExecutedTreeValidation<'a> {
    /// Whether nothing of the page can be seen.
    pub(super) draws_nothing: &'a dyn Fn() -> bool,
    pub(super) static_document: bool,
    pub(super) allow_static_module_scripts: bool,
    pub(super) route_shell: bool,
}

const ROOT_UNPROVEN: &str = "execution-proof-missing: the executed tree does not contain the requested component root with source-map, component-marker, or entry-mount provenance";

/// Returns the route evidence when only the settled route ties the tree to the component.
pub(super) fn validate_executed_tree(
    model: &SourceModel,
    component: &str,
    execution: &Value,
    project: Option<&Path>,
    base_url: &str,
    validation: ExecutedTreeValidation<'_>,
) -> Result<Option<Value>, String> {
    let ExecutedTreeValidation {
        draws_nothing,
        static_document,
        allow_static_module_scripts,
        route_shell,
    } = validation;
    validate_shadow_boundaries(execution)?;
    if static_document {
        validate_static_document_execution(execution, allow_static_module_scripts)?;
    } else {
        validate_client_mount(execution, draws_nothing)?;
    }
    let Some(component_model) = model.components.iter().find(|entry| entry.id == component) else {
        return Err(format!(
            "component {component} does not exist in the source model"
        ));
    };
    let (root_tag, proof_location) = match &component_model.root {
        Node::Element(root) => (intrinsic_dom_tag(root), &root.location),
        _ => (None, &component_model.location),
    };
    let tree = execution
        .get("tree")
        .ok_or_else(|| "execution output has no settled DOM tree".to_owned())?;
    if static_document {
        validate_mounted_document(model, component, execution, base_url)?;
        validate_static_root(model, component, execution, tree, root_tag, base_url)?;
        return Ok(None);
    }
    let document_proven = document_root_proof(
        execution,
        tree,
        model,
        component,
        proof_location,
        project,
        base_url,
    );
    if !document_proven && execution.pointer("/input/sitePrefix").is_some() {
        return Err("execution-proof-missing: the deployed document did not retain its mapped route and content".to_owned());
    }
    let (requested_route, bound_screens) = bound_screens_for_url(model, component, base_url);
    let is_bound = !bound_screens.is_empty();
    let settled_at_route = settled_url_matches_route(execution, base_url);
    let end_line = location_end_line(project, proof_location);
    if (route_shell && is_bound && settled_at_route && kept_server_markup(&execution["mount"]))
        || document_proven
        || execution_tree_has_root_proof(
            tree,
            model,
            component,
            root_tag,
            proof_location,
            end_line,
            project,
        )
        // The server answered for the route itself, and the page is still there: what it shows is
        // the screen. A page that shows nothing says why below.
        || (is_served(execution) && is_bound && settled_at_route && !draws_nothing())
    {
        return Ok(None);
    }
    let is_placeholder = matches!(&component_model.root, Node::Placeholder(_));
    if is_placeholder && is_bound && !settled_at_route {
        let expected = requested_route.as_deref().unwrap_or(base_url);
        let actual =
            settled_route_from_execution(execution).unwrap_or_else(|| "unknown".to_owned());
        return Err(format!(
            "execution-route-mismatch: requested route {expected} settled at {actual}"
        ));
    }
    let target = MountProofTarget {
        component_id: component,
        tag: root_tag,
        location: proof_location,
        end_line,
    };
    if !entry_mount_proof(execution, tree, model, &target, project, base_url) {
        return Err(ROOT_UNPROVEN.to_owned());
    }
    if !is_placeholder {
        return Ok(None);
    }
    let route = requested_route
        .ok_or("execution-route-mismatch: requested URL does not identify a valid route")?;
    if !is_bound {
        return Err(format!(
            "execution-route-mismatch: route {route} is not bound to component {component}"
        ));
    }
    if let Some(wrong_marker) = conflicting_component_marker(tree, model, component) {
        return Err(format!(
            "execution-route-mismatch: route {route} rendered component marker {wrong_marker} instead of {component}"
        ));
    }
    Ok(Some(executed_route_evidence(
        component, route, execution, base_url,
    )))
}

/// Requires what every executed page has to show, for a page that no screen of the model is.
pub(super) fn validate_page_without_screen(
    execution: &Value,
    draws_nothing: &dyn Fn() -> bool,
) -> Result<(), String> {
    validate_shadow_boundaries(execution)?;
    validate_client_mount(execution, draws_nothing)
}

/// Starts the reason of a run whose client drew nothing.
pub(super) const MOUNT_UNPROVEN: &str = "execution-mount-unproven";

/// Whether the client of a run that failed for `reason` left nothing to see: it mounted nothing,
/// or it took away again all that it had mounted.
pub(super) fn left_nothing(execution: &Value, reason: &str) -> bool {
    let mount = &execution["mount"];
    let took_all_away = || {
        let added = mount["addedElements"].as_array();
        added.is_some_and(|added| {
            !added.is_empty() && added.iter().all(|one| one["presentAtSettle"] == false)
        }) && mount["shellHasServerMarkup"] != true
    };
    reason.starts_with(MOUNT_UNPROVEN) || reason.starts_with(ROOT_UNPROVEN) && took_all_away()
}

/// Requires proof that the client mounted, or that the server markup it kept has its boot data.
fn validate_client_mount(
    execution: &Value,
    draws_nothing: &dyn Fn() -> bool,
) -> Result<(), String> {
    if !execution_completed_without_fatal_error(execution) {
        let reason = execution
            .pointer("/moduleError/message")
            .and_then(Value::as_str)
            .unwrap_or("client module evaluation failed");
        return Err(format!("execution-failed: {reason}"));
    }
    let mount = execution
        .get("mount")
        .filter(|mount| mount.is_object())
        .ok_or_else(|| "execution-output-invalid: missing client mount evidence".to_owned())?;
    if kept_server_markup(mount) {
        if mount["inlineScriptDataCount"].as_u64() == Some(0) && !is_served(execution) {
            return Err(
                "execution-input-missing: the server-rendered shell has no serialized boot-data contract"
                    .to_owned(),
            );
        }
    } else if mount["clientMounted"].as_bool() != Some(true) && draws_nothing() {
        return Err(format!(
            "{MOUNT_UNPROVEN}: the client added no element to the body and nothing in it can be seen"
        ));
    }
    Ok(())
}

fn kept_server_markup(mount: &Value) -> bool {
    mount["shellHasServerMarkup"].as_bool() == Some(true)
        && mount["initialShellMarkupReplaced"].as_bool() != Some(true)
}

/// A static document served below a site prefix must keep its own body and mapped address.
fn validate_mounted_document(
    model: &SourceModel,
    component: &str,
    execution: &Value,
    base_url: &str,
) -> Result<(), String> {
    let Some(prefix) = execution
        .pointer("/input/sitePrefix")
        .and_then(Value::as_str)
    else {
        return Ok(());
    };
    let is_mapped_route = |path: &str| {
        url::Url::parse(base_url)
            .is_ok_and(|url| url.path().strip_prefix(prefix) == path.strip_prefix('/'))
            && model.screens.iter().any(|screen| {
                screen.component == component && screen.route.as_deref() == Some(path)
            })
    };
    let binding = &execution["routing"]["documentBinding"];
    if valid_asset_prefix(prefix)
        && execution["settledUrl"] == base_url
        && binding["matched"] == true
        && binding["retainedBody"] == true
        && execution
            .pointer("/routing/retainedMappedRoute")
            .and_then(Value::as_str)
            .is_some_and(is_mapped_route)
    {
        Ok(())
    } else {
        Err("execution-proof-missing: mounted static document did not retain its original body and address".into())
    }
}

fn validate_static_root(
    model: &SourceModel,
    component: &str,
    execution: &Value,
    tree: &Value,
    root_tag: Option<&str>,
    base_url: &str,
) -> Result<(), String> {
    if let Some(binding) = dialog::binding(model, component) {
        if static_document_root_proof(tree, Some("html"))
            && dialog::settled(execution, &binding).is_some()
            && execution["settledUrl"] == base_url
        {
            return Ok(());
        }
        return Err(
            "execution-proof-missing: mapped trigger did not open its shipped dialog".into(),
        );
    }
    if static_document_root_proof(tree, root_tag) {
        Ok(())
    } else {
        Err(ROOT_UNPROVEN.to_owned())
    }
}

fn executed_route_evidence(
    component: &str,
    expected_route: String,
    execution: &Value,
    base_url: &str,
) -> Value {
    let settled_url = execution
        .get("settledUrl")
        .and_then(Value::as_str)
        .or_else(|| execution.pointer("/location/href").and_then(Value::as_str))
        .unwrap_or(base_url);
    let routing_mode = execution
        .pointer("/routing/observedMode")
        .and_then(Value::as_str)
        .filter(|mode| matches!(*mode, "hash" | "path"))
        .unwrap_or("unresolved");
    let pending_requests = execution
        .pointer("/network/pending")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or_default();
    json!({
        "kind": "executed-route",
        "component": component,
        "expectedRoute": expected_route,
        "requestedUrl": base_url,
        "settledRoute": settled_route_from_execution(execution)
            .unwrap_or_else(|| expected_route.clone()),
        "settledUrl": settled_url,
        "routingMode": routing_mode,
        "routingEvidence": execution.get("routing").cloned().unwrap_or(Value::Null),
        "pendingRequests": pending_requests,
    })
}

#[cfg(test)]
mod tests {
    use super::super::test_support::screens_model;
    use super::{
        ExecutedTreeValidation, MOUNT_UNPROVEN, ROOT_UNPROVEN, left_nothing, validate_executed_tree,
    };
    use serde_json::{Value, json};

    #[test]
    fn a_client_that_took_everything_away_left_nothing() {
        let page = |present: &[bool], server_markup: bool| {
            let added = present.iter().map(|one| json!({"presentAtSettle": one}));
            json!({"mount": {
                "addedElements": added.collect::<Vec<Value>>(),
                "shellHasServerMarkup": server_markup,
            }})
        };
        assert!(left_nothing(&page(&[], false), MOUNT_UNPROVEN));
        assert!(left_nothing(&page(&[false, false], false), ROOT_UNPROVEN));
        // Something is there, but not the screen.
        assert!(!left_nothing(&page(&[false, true], false), ROOT_UNPROVEN));
        assert!(!left_nothing(&page(&[], false), ROOT_UNPROVEN));
        assert!(!left_nothing(&page(&[false], true), ROOT_UNPROVEN));
        assert!(!left_nothing(&page(&[false], false), "execution-failed: a"));
    }

    #[test]
    fn a_page_of_the_running_server_is_the_screen_of_its_route() {
        let mut model = screens_model(&[("/", "home"), ("/other", "other")]);
        for name in ["home", "other"] {
            let location =
                json!({"file": "src/app.ts", "line": 1, "column": 1, "start": 0, "end": 1});
            let component = serde_json::from_value(json!({
                "id": name, "name": name, "location": location,
                "root": {
                    "kind": "element", "id": name, "tag": "main", "props": {}, "children": [],
                    "location": location,
                },
            }));
            model.components.push(component.expect("a component"));
        }
        // No element of the page says which place of the source it comes from.
        let page = |settled: &str, served: bool| {
            let mut page = json!({
                "completedWithoutFatalError": true,
                "mount": {"clientMounted": true},
                "settledUrl": settled,
                "tree": {"kind": "element", "tag": "html", "children": []},
            });
            if served {
                page["served"] = json!({});
            }
            page
        };
        let shown = |component: &str, page: &Value, is_empty: bool| {
            validate_executed_tree(
                &model,
                component,
                page,
                None,
                "http://localhost:5173/",
                ExecutedTreeValidation {
                    draws_nothing: &|| is_empty,
                    static_document: false,
                    allow_static_module_scripts: false,
                    route_shell: false,
                },
            )
        };
        let home = page("http://localhost:5173/", true);
        assert_eq!(shown("home", &home, false), Ok(None));
        let unproven = Err(ROOT_UNPROVEN.to_owned());
        assert_eq!(shown("home", &home, true), unproven);
        assert_eq!(shown("other", &home, false), unproven);
        let built = page("http://localhost:5173/", false);
        assert_eq!(shown("home", &built, false), unproven);
        let elsewhere = page("http://localhost:5173/sign-in", true);
        assert_eq!(shown("home", &elsewhere, false), unproven);
    }
}
